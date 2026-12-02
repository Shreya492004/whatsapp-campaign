//! Roles and the role permission matrix, loaded from `shared/permissions.json`
//! (the same file the web app uses to decide what to show).

use std::collections::HashMap;
use std::fmt;
use std::str::FromStr;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

/// types/roles.ts `Role`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Owner,
    Admin,
    Marketer,
    Agent,
    Viewer,
}

impl Role {
    pub const ALL: [Role; 5] = [
        Role::Owner,
        Role::Admin,
        Role::Marketer,
        Role::Agent,
        Role::Viewer,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Owner => "owner",
            Role::Admin => "admin",
            Role::Marketer => "marketer",
            Role::Agent => "agent",
            Role::Viewer => "viewer",
        }
    }

    /// `ROLE_LABELS` in types/roles.ts.
    pub fn label(self) -> &'static str {
        match self {
            Role::Owner => "Owner",
            Role::Admin => "Admin",
            Role::Marketer => "Marketer",
            Role::Agent => "Agent",
            Role::Viewer => "Viewer",
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Role {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Role::ALL
            .into_iter()
            .find(|r| r.as_str() == s)
            .ok_or_else(|| anyhow::anyhow!("unknown role {s:?}"))
    }
}

macro_rules! permissions {
    ($($variant:ident => $name:literal),* $(,)?) => {
        /// config/permissions.ts `Permission`.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum Permission {
            $( #[serde(rename = $name)] $variant, )*
        }

        impl Permission {
            pub const ALL: &'static [Permission] = &[$(Permission::$variant),*];

            pub fn as_str(self) -> &'static str {
                match self {
                    $(Permission::$variant => $name,)*
                }
            }
        }
    };
}

permissions! {
    DashboardView => "dashboard:view",
    TeamView => "team:view",
    TeamInvite => "team:invite",
    TeamManage => "team:manage",
    TeamAudit => "team:audit",
    WhatsappView => "whatsapp:view",
    WhatsappConnect => "whatsapp:connect",
    WhatsappDisconnect => "whatsapp:disconnect",
    ContactsView => "contacts:view",
    ContactsManage => "contacts:manage",
    ContactsExport => "contacts:export",
    TemplatesView => "templates:view",
    TemplatesManage => "templates:manage",
    CampaignsView => "campaigns:view",
    CampaignsManage => "campaigns:manage",
    InboxView => "inbox:view",
    InboxAll => "inbox:all",
    InboxReply => "inbox:reply",
    RepliesManage => "replies:manage",
    AutomationView => "automation:view",
    AutomationManage => "automation:manage",
    AnalyticsView => "analytics:view",
    BillingView => "billing:view",
    BillingManage => "billing:manage",
    SettingsBusiness => "settings:business",
    SettingsAudit => "settings:audit",
}

impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

pub const PERMISSIONS_JSON: &str = include_str!("../../../shared/permissions.json");

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MatrixFile {
    permissions: Vec<Permission>,
    roles: HashMap<Role, Vec<Permission>>,
    assignable_roles: HashMap<Role, Vec<Role>>,
}

#[derive(Debug)]
struct Matrix {
    roles: HashMap<Role, Vec<Permission>>,
    assignable: HashMap<Role, Vec<Role>>,
}

fn parse_matrix(json: &str) -> anyhow::Result<Matrix> {
    let file: MatrixFile = serde_json::from_str(json)?;
    if file.permissions != Permission::ALL {
        anyhow::bail!("shared/permissions.json `permissions` does not match the Permission enum");
    }
    for role in Role::ALL {
        if !file.roles.contains_key(&role) || !file.assignable_roles.contains_key(&role) {
            anyhow::bail!("shared/permissions.json has no entry for role {role}");
        }
    }
    Ok(Matrix {
        roles: file.roles,
        assignable: file.assignable_roles,
    })
}

static MATRIX: LazyLock<Matrix> =
    LazyLock::new(|| parse_matrix(PERMISSIONS_JSON).expect("shared/permissions.json is valid"));

/// Parses the matrix now so a bad file stops startup instead of a request.
pub fn init() {
    LazyLock::force(&MATRIX);
}

pub fn has_permission(role: Role, permission: Permission) -> bool {
    MATRIX.roles[&role].contains(&permission)
}

/// Roles this role may invite or assign. Ownership transfer is a separate flow.
pub fn assignable_roles(role: Role) -> &'static [Role] {
    &MATRIX.assignable[&role]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_matrix_matches_the_enum() {
        parse_matrix(PERMISSIONS_JSON).unwrap();
    }

    #[test]
    fn owner_has_everything_and_admin_lacks_two() {
        for &p in Permission::ALL {
            assert!(has_permission(Role::Owner, p), "{p}");
        }
        assert!(!has_permission(Role::Admin, Permission::WhatsappDisconnect));
        assert!(!has_permission(Role::Admin, Permission::BillingManage));
        let admin = Permission::ALL
            .iter()
            .filter(|&&p| has_permission(Role::Admin, p))
            .count();
        assert_eq!(admin, Permission::ALL.len() - 2);
    }

    #[test]
    fn spot_checks_from_the_web_matrix() {
        assert!(has_permission(Role::Agent, Permission::InboxReply));
        assert!(!has_permission(Role::Agent, Permission::InboxAll));
        assert!(has_permission(Role::Marketer, Permission::ContactsExport));
        assert!(!has_permission(Role::Viewer, Permission::ContactsManage));
        assert_eq!(
            assignable_roles(Role::Admin),
            [Role::Marketer, Role::Agent, Role::Viewer]
        );
        assert!(assignable_roles(Role::Agent).is_empty());
    }

    #[test]
    fn serde_names_match_the_web() {
        assert_eq!(
            serde_json::to_string(&Permission::SettingsAudit).unwrap(),
            "\"settings:audit\""
        );
        assert_eq!(
            serde_json::to_string(&Role::Marketer).unwrap(),
            "\"marketer\""
        );
        assert_eq!("agent".parse::<Role>().unwrap(), Role::Agent);
    }
}
