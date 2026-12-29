//! UI Automation names for the drawn menu: a Menu with one invokable MenuItem per row.

use std::cell::Cell;
use std::rc::Rc;

use windows::core::{implement, Error, IUnknown, Result, VARIANT};
use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::VT_I4;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::window::WM_MENU_PICK;

pub struct Row {
    /// Index into the entries.
    pub row: usize,
    pub name: String,
    pub rect: UiaRect,
}

pub struct Tree {
    pub hwnd: Cell<isize>,
    pub name: String,
    pub bounds: UiaRect,
    pub rows: Vec<Row>,
    pub selected: Cell<Option<usize>>,
}

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot, IInvokeProvider)]
struct Node {
    tree: Rc<Tree>,
    /// Position in `tree.rows`; `None` is the menu itself.
    at: Option<usize>,
}

pub fn root(tree: Rc<Tree>) -> IRawElementProviderSimple {
    Node { tree, at: None }.into()
}

/// Releases what UI Automation holds for `hwnd`.
pub fn release(hwnd: HWND) {
    // SAFETY: The documented "window is going away" call.
    unsafe { UiaReturnRawElementProvider(hwnd, WPARAM(0), LPARAM(0), None) };
}

fn fragment(tree: &Rc<Tree>, at: Option<usize>) -> Result<IRawElementProviderFragment> {
    Ok(Node { tree: tree.clone(), at }.into())
}

/// "No such element": success with a null pointer.
fn none<T>() -> Result<T> {
    Err(Error::empty())
}

impl Tree {
    fn position(&self, row: Option<usize>) -> Option<usize> {
        self.rows.iter().position(|r| Some(r.row) == row)
    }

    fn raise(self: &Rc<Self>, at: Option<usize>, event: UIA_EVENT_ID) {
        // SAFETY: A live provider; nothing happens without a listening client.
        unsafe {
            if UiaClientsAreListening().as_bool() {
                let node: IRawElementProviderSimple = Node { tree: self.clone(), at }.into();
                let _ = UiaRaiseAutomationEvent(&node, event);
            }
        }
    }

    /// Tells screen readers that the menu opened, and on which row.
    pub fn opened(self: &Rc<Self>, selected: Option<usize>) {
        self.raise(None, UIA_MenuOpenedEventId);
        self.focus(selected);
    }

    /// The highlighted row changed.
    pub fn focus(self: &Rc<Self>, row: Option<usize>) {
        self.selected.set(row);
        if let Some(at) = self.position(row) {
            self.raise(Some(at), UIA_AutomationFocusChangedEventId);
        }
    }
}

// The UI Automation ids are matched by their Windows names
#[allow(non_upper_case_globals)]
impl IRawElementProviderSimple_Impl for Node_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        // Calls arrive on the menu's own thread
        Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading)
    }

    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
        if pattern != UIA_InvokePatternId || self.at.is_none() {
            return none();
        }
        let invoke: IInvokeProvider = Node { tree: self.tree.clone(), at: self.at }.into();
        Ok(invoke.into())
    }

    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let row = self.at.map(|i| &self.tree.rows[i]);
        Ok(match property {
            UIA_ControlTypePropertyId => VARIANT::from(if row.is_some() { UIA_MenuItemControlTypeId.0 } else { UIA_MenuControlTypeId.0 }),
            UIA_NamePropertyId => VARIANT::from(row.map_or(self.tree.name.as_str(), |r| r.name.as_str())),
            UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId | UIA_IsEnabledPropertyId => VARIANT::from(true),
            UIA_IsKeyboardFocusablePropertyId => VARIANT::from(row.is_some()),
            UIA_HasKeyboardFocusPropertyId => VARIANT::from(row.is_some_and(|r| self.tree.selected.get() == Some(r.row))),
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        match self.at {
            // SAFETY: Our own window.
            None => unsafe { UiaHostProviderFromHwnd(HWND(self.tree.hwnd.get() as *mut _)) },
            Some(_) => none(),
        }
    }
}

#[allow(non_upper_case_globals)]
impl IRawElementProviderFragment_Impl for Node_Impl {
    fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let last = self.tree.rows.len().checked_sub(1);
        let to = match (self.at, direction) {
            (None, NavigateDirection_FirstChild) => last.map(|_| Some(0)),
            (None, NavigateDirection_LastChild) => last.map(Some),
            (Some(_), NavigateDirection_Parent) => Some(None),
            (Some(i), NavigateDirection_NextSibling) => (Some(i) < last).then_some(Some(i + 1)),
            (Some(i), NavigateDirection_PreviousSibling) => i.checked_sub(1).map(Some),
            _ => None,
        };
        to.map_or_else(none, |at| fragment(&self.tree, at))
    }

    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        // The window's own id identifies the root
        let Some(i) = self.at else { return Ok(std::ptr::null_mut()) };
        let parts = [UiaAppendRuntimeId as i32, i as i32 + 1];
        // SAFETY: A two element i32 vector, filled within its bounds; UI Automation frees it.
        unsafe {
            let array = SafeArrayCreateVector(VT_I4, 0, parts.len() as u32);
            if array.is_null() {
                return Err(E_FAIL.into());
            }
            for (index, part) in parts.iter().enumerate() {
                SafeArrayPutElement(array, &(index as i32), std::ptr::from_ref(part).cast())?;
            }
            Ok(array)
        }
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(self.at.map_or(self.tree.bounds, |i| self.tree.rows[i].rect))
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Node { tree: self.tree.clone(), at: None }.into())
    }
}

impl IRawElementProviderFragmentRoot_Impl for Node_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let inside = |r: &UiaRect| x >= r.left && x < r.left + r.width && y >= r.top && y < r.top + r.height;
        let at = self.tree.rows.iter().position(|r| inside(&r.rect));
        fragment(&self.tree, at)
    }

    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        self.tree.position(self.tree.selected.get()).map_or_else(none, |i| fragment(&self.tree, Some(i)))
    }
}

impl IInvokeProvider_Impl for Node_Impl {
    fn Invoke(&self) -> Result<()> {
        let row = self.at.map(|i| self.tree.rows[i].row).ok_or_else(|| Error::from(E_FAIL))?;
        // SAFETY: Posting to the menu window; invoking must return before the menu closes.
        unsafe { PostMessageW(HWND(self.tree.hwnd.get() as *mut _), WM_MENU_PICK, WPARAM(row), LPARAM(0)) }
    }
}
