use crate::{tracking::text_length, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use url::Url;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    File,
    Folder,
    Web,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Resource {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub target: String,
}
fn path_target(value: &str) -> bool {
    if value.starts_with(r"\\.\") || value.to_ascii_uppercase().starts_with(r"\\?\GLOBALROOT") {
        return false;
    }
    let value = value.strip_prefix(r"\\?\").unwrap_or(value);
    let bytes = value.as_bytes();
    let drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    let unc = value
        .strip_prefix(r"\\")
        .or_else(|| value.strip_prefix(r"UNC\"))
        .is_some_and(|unc| {
            let parts: Vec<_> = unc.split('\\').filter(|part| !part.is_empty()).collect();
            parts.len() >= 2 && parts[0] != "?" && parts[0] != "."
        });
    drive || unc || value.starts_with('/')
}
impl Resource {
    pub fn new(id: &str, kind: Kind, target: &str, title: Option<&str>) -> Result<Self> {
        // Validate user input before deriving a label; persisted legacy records
        // retain the older validate() contract below.
        if kind == Kind::Web {
            validate_web_input(target)?;
        }
        let target = target.trim();
        let title = match title.map(str::trim).filter(|title| !title.is_empty()) {
            Some(title) => title.to_string(),
            None => {
                if kind == Kind::Web {
                    Url::parse(target)
                        .ok()
                        .and_then(|url| url.host_str().map(str::to_owned))
                        .unwrap_or_default()
                } else {
                    target
                        .trim_end_matches(['\\', '/'])
                        .rsplit(['\\', '/'])
                        .next()
                        .unwrap_or(target)
                        .into()
                }
            }
        };
        let resource = Self {
            id: id.into(),
            kind,
            title,
            target: target.into(),
        };
        resource.validate()?;
        Ok(resource)
    }
    pub fn validate(&self) -> Result<()> {
        if self.id.is_empty() || text_length(&self.id) > 100 {
            return Err("资料标识无效".into());
        }
        if self.title.trim().is_empty() || text_length(&self.title) > 200 {
            return Err("资料名称须为 1–200 个字符".into());
        }
        if self.target.is_empty()
            || text_length(&self.target) > 32767
            || self
                .target
                .chars()
                .any(|ch| ch == '\0' || ch == '\r' || ch == '\n')
        {
            return Err("资料地址无效".into());
        }
        if self.kind == Kind::Web {
            let url = Url::parse(&self.target).map_err(|_| "网页地址无效")?;
            if !matches!(url.scheme(), "http" | "https")
                || url.host_str().is_none()
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return Err("请使用 http 或 https 网页地址".into());
            }
        } else if !path_target(&self.target) {
            return Err("请选择文件或文件夹的完整路径".into());
        }
        Ok(())
    }
    pub fn relocated(&self, target: &str) -> Result<Self> {
        Self::new(&self.id, self.kind, target, Some(&self.title))
    }
    pub fn identity(&self) -> String {
        if self.kind == Kind::Web {
            Url::parse(&self.target)
                .map(|url| url.to_string())
                .unwrap_or_else(|_| self.target.clone())
        } else {
            self.target
                .replace('/', "\\")
                .trim_end_matches('\\')
                .to_lowercase()
        }
    }
}
fn validate_web_input(input: &str) -> Result<()> {
    let target = input.trim();
    if target.is_empty() {
        return Err("先填写网页地址".into());
    }
    let invalid = || "网页地址格式不正确，例如 https://example.com".to_string();
    if text_length(target) > 32767
        || input.chars().any(char::is_control)
        || target.chars().any(char::is_whitespace)
        || target.contains('\\')
    {
        return Err(invalid());
    }
    let (scheme, remainder) = target.split_once("://").ok_or_else(invalid)?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return Err(invalid());
    }
    let authority = remainder.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') {
        return Err(invalid());
    }
    let url = Url::parse(target).map_err(|_| invalid())?;
    if !url.has_host() || !url.username().is_empty() || url.password().is_some() {
        return Err(invalid());
    }
    Ok(())
}
pub fn validate_list(resources: &[Resource]) -> Result<()> {
    validate_with_limit(resources, 32)
}
pub fn validate_retained_list(resources: &[Resource]) -> Result<()> {
    validate_with_limit(resources, 64)
}
fn validate_with_limit(resources: &[Resource], limit: usize) -> Result<()> {
    if resources.len() > limit {
        return Err(format!(
            "每项最多保留 {limit} 份资料，已停止操作并保留全部原件"
        ));
    }
    let mut ids = HashSet::new();
    let mut targets = HashSet::new();
    for resource in resources {
        resource.validate()?;
        if !ids.insert(&resource.id) {
            return Err("资料标识重复".into());
        }
        if !targets.insert((resource.kind, resource.identity())) {
            return Err("这份资料已经关联".into());
        }
    }
    Ok(())
}
/// Changed command inputs use the current rules; byte-identical existing
/// references remain usable when editing unrelated fields of legacy records.
pub fn normalize_input_list(resources: &[Resource], current: &[Resource]) -> Result<Vec<Resource>> {
    let next = resources
        .iter()
        .map(|resource| {
            if current.contains(resource) {
                Ok(resource.clone())
            } else {
                Resource::new(
                    &resource.id,
                    resource.kind,
                    &resource.target,
                    Some(&resource.title),
                )
            }
        })
        .collect::<Result<Vec<_>>>()?;
    validate_list(&next)?;
    Ok(next)
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Owner {
    Todo { id: String },
    Matter { id: String },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "payload",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum Command {
    Attach {
        owner: Owner,
        kind: Kind,
        target: String,
        #[serde(default)]
        title: Option<String>,
    },
    AttachLocal {
        owner: Owner,
        kind: Kind,
        target: String,
        #[serde(default)]
        title: Option<String>,
    },
    DetachTodo {
        owner: Owner,
    },
    Remove {
        owner: Owner,
        resource_id: String,
    },
    Relocate {
        owner: Owner,
        resource_id: String,
        target: String,
        #[serde(default)]
        title: Option<String>,
    },
}
impl Command {
    pub fn owner(&self) -> &Owner {
        match self {
            Self::Attach { owner, .. }
            | Self::AttachLocal { owner, .. }
            | Self::DetachTodo { owner }
            | Self::Remove { owner, .. }
            | Self::Relocate { owner, .. } => owner,
        }
    }
    pub fn apply(&self, current: &[Resource], new_id: &str) -> Result<Vec<Resource>> {
        let mut next = current.to_vec();
        match self {
            Self::Attach {
                kind,
                target,
                title,
                ..
            }
            | Self::AttachLocal {
                kind,
                target,
                title,
                ..
            } => next.push(Resource::new(new_id, *kind, target, title.as_deref())?),
            Self::DetachTodo { .. } => return Err("解除待办关联不是资料列表操作".into()),
            Self::Remove { resource_id, .. } => {
                let index = next
                    .iter()
                    .position(|resource| resource.id == *resource_id)
                    .ok_or("资料关联已不存在")?;
                next.remove(index);
            }
            Self::Relocate {
                resource_id,
                target,
                title,
                ..
            } => {
                let index = next
                    .iter()
                    .position(|resource| resource.id == *resource_id)
                    .ok_or("资料关联已不存在")?;
                let current = &next[index];
                next[index] = Resource::new(
                    &current.id,
                    current.kind,
                    target,
                    Some(title.as_deref().unwrap_or(&current.title)),
                )?;
            }
        }
        if matches!(self, Self::Attach { .. } | Self::AttachLocal { .. }) {
            validate_list(&next)?;
        } else {
            validate_retained_list(&next)?;
        }
        Ok(next)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct OwnedResource {
    pub owner: Owner,
    pub resource: Resource,
}

/// Local differences are intentional; exact legacy copies are removed only by migration.
pub fn effective(
    matter: &crate::tracking::Matter,
    todos: &crate::todos::Document,
) -> Vec<OwnedResource> {
    let local = matter.resources.iter().map(|resource| OwnedResource {
        owner: Owner::Matter {
            id: matter.id.clone(),
        },
        resource: resource.clone(),
    });
    let shared = todos
        .todos
        .iter()
        .chain(&todos.archive)
        .find(|todo| Some(&todo.id) == matter.todo_id.as_ref() && todo.deleted_at.is_none())
        .into_iter()
        .flat_map(|todo| {
            todo.resources.iter().map(|resource| OwnedResource {
                owner: Owner::Todo {
                    id: todo.id.clone(),
                },
                resource: resource.clone(),
            })
        });
    let mut seen = HashSet::new();
    local
        .chain(shared)
        .filter(|row| seen.insert((row.resource.kind, row.resource.identity())))
        .collect()
}

pub fn migrate_links(
    document: &crate::tracking::Document,
    todos: &crate::todos::Document,
) -> Result<crate::tracking::Document> {
    if document.version < 3 {
        return Ok(document.clone());
    }
    if let Some(version) = document.extra.get("resourceLinksVersion") {
        if version.as_u64() != Some(1) {
            return Err("资料关联版本不受支持".into());
        }
        return Ok(document.clone());
    }
    let mut next = document.clone();
    for matter in next
        .activities
        .iter_mut()
        .chain(next.trash.iter_mut().map(|entry| &mut entry.activity))
    {
        if let Some(todo) = todos
            .todos
            .iter()
            .chain(&todos.archive)
            .find(|todo| Some(&todo.id) == matter.todo_id.as_ref() && todo.deleted_at.is_none())
        {
            matter
                .resources
                .retain(|local| !todo.resources.contains(local));
        }
    }
    next.extra.insert("resourceLinksVersion".into(), 1.into());
    next.validate()?;
    Ok(next)
}

pub fn detach(matter: &mut crate::tracking::Matter, todos: &crate::todos::Document) -> Result<()> {
    let mut retained: Vec<Resource> = effective(matter, todos)
        .into_iter()
        .map(|row| row.resource)
        .collect();
    let mut ids = HashSet::new();
    for (index, resource) in retained.iter_mut().enumerate() {
        if !ids.insert(resource.id.clone()) {
            let base = format!("retained-{index}");
            let mut suffix = 0;
            loop {
                let candidate = format!("{base}-{suffix}");
                suffix += 1;
                if ids.insert(candidate.clone()) {
                    resource.id = candidate;
                    break;
                }
            }
        }
    }
    validate_retained_list(&retained)?;
    matter.resources = retained;
    matter.todo_id = None;
    Ok(())
}
