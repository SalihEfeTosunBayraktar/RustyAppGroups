//! A resolvable identity stored next to an item path, so the item can be found again when an
//! update moves its exe. Kept inside `PathData.extra` under one key: older files load unchanged and
//! AppGroup ignores the extra field.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::group::PathData;

/// Key of the identity object inside an item.
pub const IDENTITY_KEY: &str = "appIdentity";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppIdentity {
    /// AppUserModelID of the app's window (packaged apps and Squirrel apps set one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aumid: Option<String>,
    /// Start menu shortcut that launches the app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lnk: Option<String>,
}

impl AppIdentity {
    pub fn is_empty(&self) -> bool {
        self.aumid.is_none() && self.lnk.is_none()
    }
}

impl PathData {
    /// The stored identity; a missing or malformed value is `None`.
    pub fn identity(&self) -> Option<AppIdentity> {
        let value = self.extra.get(IDENTITY_KEY)?;
        serde_json::from_value::<AppIdentity>(value.clone()).ok().filter(|i| !i.is_empty())
    }

    /// Stores `identity`; an empty one removes the key.
    pub fn set_identity(&mut self, identity: &AppIdentity) {
        match serde_json::to_value(identity) {
            Ok(value @ Value::Object(_)) if !identity.is_empty() => {
                self.extra.insert(IDENTITY_KEY.to_string(), value);
            }
            _ => {
                self.extra.shift_remove(IDENTITY_KEY);
            }
        }
    }
}
