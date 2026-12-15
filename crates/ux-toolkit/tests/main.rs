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
mod php_test;
mod support;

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

/// tests/Doc.
mod doc {
    mod inline_examples_converter_test;
    mod md_twig_converter_test;
}

/// tests/Installer.
mod installer {
    mod diff_highlighter_test;
    mod installer_test;
    mod pool_resolver_test;
    mod pool_test;
}

/// tests/Kit.
mod kit {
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
            mod doc_checker_test;
            mod doc_heading_level_checker_test;
        }
    }
}

/// tests/Markdown.
mod markdown {
    mod code_options_test;
}

/// tests/Preview.
mod preview {
    mod preview_assets_generator_test;
    mod preview_import_map_config_reader_test;
    mod preview_kit_registry_test;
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
