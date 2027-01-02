//! The tests, built as one binary: one link instead of one per file.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    non_snake_case,
    reason = "test code; test names are PHPUnit's"
)]

mod component_attributes_test;
mod component_event_test;
mod component_extension_test;
mod component_factory_test;
mod component_lexer_test;
mod component_listener_scopes_pass_test;
mod component_node_test;
mod component_parser_test;
mod component_properties_cache_test;
mod component_properties_test;
mod component_props_parser_test;
mod component_stack_test;
mod component_template_finder_test;
mod computed_properties_proxy_test;
mod dynamic_template_test;
mod embedded_component_test;
mod expose_in_template_trait_inheritance_test;
mod fixture_components;
mod integration_component_factory_test;
mod interacts_with_twig_components_test;
mod kernel;
mod mergeable_extension;
mod mergeable_tokens;
mod outer_block_name;
mod outer_block_name_extension;
mod objects_by_name;
mod provide_inject_test;
mod render_variables_test;
mod twig_component_data_collector_test;
mod twig_component_debug_command_test;
mod twig_component_extension_test;
mod twig_component_logger_listener_test;
mod twig_pre_lexer_test;
