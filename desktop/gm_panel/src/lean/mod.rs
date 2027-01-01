//! Lean in the editor: colours, the language server, goals and Unicode input
//! (`SPECS.md`, section 4.2). Zed offers Lean only as an extension from its own registry,
//! which GrandMath does not use.

mod calls;
mod lens;
mod server;
mod typing;

pub use lens::Lens;
pub use server::serve;

use std::borrow::Cow;
use std::sync::Arc;

use futures::FutureExt as _;
use gpui::App;
use language::{LanguageConfig, LanguageName, LanguageQueries, LanguageRegistry, LoadedLanguage};
use project::ManifestProvidersStore;
use settings::{SemanticTokens, SettingsContent};

pub(crate) const LEAN: &str = "Lean";

/// Adds Lean to the languages that the editor knows.
pub fn init(languages: &LanguageRegistry, cx: &mut App) -> Result<(), String> {
    let config = LanguageConfig::from_toml(include_str!("config.toml"))
        .map_err(|error| error.to_string())?;
    languages.register_native_grammars([("lean", tree_sitter_lean::LANGUAGE)]);
    let name = LanguageName::new(LEAN);
    languages.register_lsp_adapter(name.clone(), Arc::new(server::LeanServer));
    ManifestProvidersStore::global(cx).register(Arc::new(server::Lakefile));
    languages.register_language(
        name,
        config.grammar.clone(),
        config.matcher.clone(),
        false,
        Some(server::Lakefile::NAME.into()),
        Arc::new(move || {
            let config = config.clone();
            async move {
                Ok(LoadedLanguage {
                    config,
                    queries: queries(),
                    context_provider: None,
                    toolchain_provider: None,
                    manifest_name: Some(server::Lakefile::NAME.into()),
                })
            }
            .boxed()
        }),
    );
    typing::init(cx);
    Ok(())
}

fn queries() -> LanguageQueries {
    LanguageQueries {
        highlights: Some(Cow::Borrowed(include_str!("highlights.scm"))),
        brackets: Some(Cow::Borrowed(include_str!("brackets.scm"))),
        outline: Some(Cow::Borrowed(include_str!("outline.scm"))),
        ..LanguageQueries::default()
    }
}

/// Lean itself knows what a name is, so its colours are added to those of the grammar.
pub fn choose_defaults(defaults: &mut SettingsContent) {
    let languages = &mut defaults.project.all_languages.languages.0;
    let lean = languages.entry(LEAN.into()).or_default();
    lean.semantic_tokens = Some(SemanticTokens::Combined);
    // Statements are long, and the picture takes half of the window.
    lean.soft_wrap = Some(settings::SoftWrap::EditorWidth);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_queries_fit_the_grammar() {
        let config = LanguageConfig::from_toml(include_str!("config.toml")).unwrap();
        let grammar = tree_sitter_lean::LANGUAGE.into();
        let lean = language::Language::new(config, Some(grammar))
            .with_queries(queries())
            .unwrap();
        assert!(
            lean.grammar()
                .is_some_and(|lean| lean.highlights_config.is_some())
        );
    }
}
