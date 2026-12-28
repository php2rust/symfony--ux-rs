//! The tests, built as one binary: each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod assert_test;
mod file_test;
mod kernel_case;
mod php_test;
mod support;
mod test_kernel;
mod ux_toolkit_bundle_test;

/// tests/Fixtures.
mod fixtures {
    mod security_twig_stub_callables;
    pub mod security_twig_stub_extension;
}

/// tests/Command.
mod command {
    mod create_kit_command_test;
    mod debug_kit_command_test;
    mod install_command_test;
    mod lint_kit_command_test;
}

/// tests/Component.
mod component {
    mod component_doc_parser_test;
    mod php_stan_type_validator_test;
    mod props_declaration_parser_test;
    mod stimulus_controller_doc_parser_test;
    mod stimulus_controller_source_test;
    mod stimulus_controller_test;
}

/// tests/Dependency.
mod dependency {
    mod constraint_version_test;
    mod dependency_parser_test;
    mod importmap_package_dependency_test;
    mod npm_package_dependency_test;
    mod php_package_dependency_test;
    mod recipe_dependency_test;
}

/// tests/DependencyInjection.
mod dependency_injection {
    mod preview_pass_test;
}

/// tests/Doc.
mod doc {
    #![expect(
        clippy::disallowed_types,
        reason = "Twig shares its environment and extensions (Rc)"
    )]

    mod all_recipes_doc_render_test;
    mod inline_examples_converter_test;
    mod md_twig_converter_test;
    mod recipe_doc_renderer_test;

    use std::any::Any;
    use std::rc::Rc;

    use symfony_ux_twig_component::twig::props_token_parser::PropsTokenParser;
    use twig::EnvironmentOptions;
    use twig::environment::Environment;
    use twig::extension::Extension;
    use twig::loader::CompiledArrayLoader;
    use twig::token_parser::TokenParser;

    use crate::generated::kernel::TEMPLATES;

    /// The `{% props %}` tag of ux-twig-component's extension, which the
    /// kernel's `twig` service has.
    #[derive(Debug)]
    struct Props;

    impl Extension for Props {
        fn name(&self) -> &'static str {
            "Symfony\\UX\\TwigComponent\\Twig\\ComponentExtension"
        }

        fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
            vec![Rc::new(PropsTokenParser)]
        }

        fn as_any(&self) -> Option<&dyn Any> {
            Some(self)
        }
    }

    /// `self::getContainer()->get('twig')`: the bundle's templates as
    /// `@UXToolkit`, `strict_variables` on.
    fn twig() -> Rc<Environment> {
        let options = EnvironmentOptions {
            strict_variables: true,
            ..EnvironmentOptions::default()
        };
        let twig = Environment::with_options(vec![Rc::new(Props)], options).unwrap();
        twig.set_loader(Rc::new(CompiledArrayLoader {
            templates: TEMPLATES,
        }));
        Rc::new(twig)
    }
}

/// tests/Functional.
mod functional {
    mod calendar_locale_rendering_test;
    mod components_rendering_test;
    mod dialog_content_rendering_test;
    mod message_scroller_button_rendering_test;
    mod progress_rendering_test;
    mod tooltip_content_rendering_test;
}

/// tests/Installer.
mod installer {
    mod component_name_rewriter_test;
    mod diff_highlighter_test;
    mod installation_directories_test;
    mod installer_test;
    mod pool_resolver_test;
    mod pool_test;
    mod stimulus_identifier_rewriter_test;
    mod sub_directory_installation_test;
}

/// tests/Kit.
mod kit {
    mod kit_context_runner_test;
    mod kit_factory_test;
    mod kit_manifest_test;
    mod kit_preview_assets_test;
    mod kit_synchronizer_test;
    mod kit_test;

    /// tests/Kit/Lint.
    mod lint {
        mod component_doc_checker_test;
        mod kit_linter_test;
        mod stimulus_controller_doc_checker_test;

        /// tests/Kit/Lint/Checker.
        mod checker {
            mod copy_files_overwrite_checker_test;
            mod copy_files_placeholder_checker_test;
            mod doc_checker_test;
            mod doc_heading_level_checker_test;
        }
    }
}

/// tests/Markdown.
mod markdown {
    #![expect(
        clippy::disallowed_types,
        reason = "Twig and league/commonmark share their environments (Rc)"
    )]

    mod alert_extension_test;
    mod code_options_test;
    mod code_preview_extension_test;
    mod fenced_code_preview_extension_test;
    mod popover_extension_test;
    mod preview_tabs_builder_test;
    mod tabs_extension_test;

    use std::rc::Rc;

    use league_commonmark::converter::MarkdownConverter;
    use league_commonmark::environment::{Environment, SharedExtension};
    use league_commonmark::extension::common_mark::CommonMarkCoreExtension;
    use php_value::PhpArray;
    use twig::loader::CompiledArrayLoader;

    use crate::generated::markdown::TEMPLATES;

    /// `new TwigEnvironment($loader)` with `templates/` as `@UXToolkit`.
    fn twig() -> Rc<twig::Environment> {
        let twig = twig::Environment::new(Vec::new()).unwrap();
        twig.set_loader(Rc::new(CompiledArrayLoader {
            templates: TEMPLATES,
        }));
        Rc::new(twig)
    }

    /// `new MarkdownConverter($environment)` on a new `Environment` with
    /// `CommonMarkCoreExtension` and `extensions`.
    fn converter(extensions: Vec<SharedExtension>) -> MarkdownConverter {
        let environment = Environment::new(&PhpArray::new()).unwrap();
        environment
            .add_extension(Rc::new(CommonMarkCoreExtension))
            .unwrap();
        for extension in extensions {
            environment.add_extension(extension).unwrap();
        }
        MarkdownConverter::new(environment)
    }

    /// `(string) $converter->convert($markdown)`.
    fn convert(converter: &MarkdownConverter, markdown: &str) -> String {
        converter
            .convert(markdown)
            .unwrap()
            .get_content()
            .to_owned()
    }
}

// Generated by build.rs from templates/markdown: exempt from the lints.
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::absolute_paths,
    reason = "build.rs output (compiled Twig templates)"
)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/templates.rs"));
}

/// tests/Preview.
mod preview {
    mod preview_assets_generator_test;
    mod preview_import_alias_compiler_test;
    mod preview_import_map_config_reader_test;
    mod preview_kernel;
    mod preview_kit_registry_test;
    mod preview_wiring_test;
}

/// tests/Recipe.
mod recipe {
    mod recipe_manifest_test;
    mod recipe_synchronizer_test;
    mod recipe_test;
}

/// tests/Registry.
mod registry {
    mod git_hub_registry_test;
    mod local_registry_test;
    mod registry_factory_test;
}
