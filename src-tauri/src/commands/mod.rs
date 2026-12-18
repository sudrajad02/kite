use std::path::PathBuf;

use crate::engines::template::TemplateContext;
use crate::error::KiteError;
use crate::models::script::EnvMutation;
use crate::storage::db::Database;

pub mod cookie;
pub mod environment;
pub mod history;
pub mod http;
pub mod importer;
pub mod settings;
pub mod sse;
pub mod trust;
pub mod workspace;
pub mod ws;

pub fn load_template_context(
    workspace_root: Option<&str>,
    env_slug: Option<&str>,
) -> TemplateContext {
    let (Some(root), Some(slug)) = (workspace_root, env_slug) else {
        return TemplateContext::empty();
    };
    if root.trim().is_empty() || slug.trim().is_empty() {
        return TemplateContext::empty();
    }
    match crate::storage::workspace::load_environment(&PathBuf::from(root), slug) {
        Ok(env) => TemplateContext::from_environment(&env),
        Err(_) => TemplateContext::empty(),
    }
}

pub fn verify_workspace_trusted_for_scripts(
    workspace_root: Option<&str>,
    db: &Database,
) -> Result<String, KiteError> {
    let root = workspace_root
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            KiteError::UntrustedWorkspace(
                "Open and trust a workspace before executing scripts".to_string(),
            )
        })?;

    if db.is_workspace_trusted(root)?.is_none() {
        return Err(KiteError::UntrustedWorkspace(format!(
            "Workspace '{root}' is not trusted to run scripts"
        )));
    }

    Ok(root.to_string())
}

pub fn persist_script_env_mutations(
    ctx: &mut TemplateContext,
    workspace_root: Option<&str>,
    env_slug: Option<&str>,
    mutations: &[EnvMutation],
) {
    if mutations.is_empty() {
        return;
    }
    for m in mutations {
        ctx.apply_mutation(&m.key, &m.value, m.is_secret);
    }
    if let (Some(root), Some(slug)) = (workspace_root, env_slug) {
        if !root.trim().is_empty() && !slug.trim().is_empty() {
            let _ = crate::storage::workspace::apply_env_mutations(
                &PathBuf::from(root),
                slug,
                mutations,
            );
        }
    }
}
