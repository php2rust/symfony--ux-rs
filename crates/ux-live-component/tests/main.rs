//! The tests, built as one binary: one link instead of one per file.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    non_snake_case,
    reason = "test code; test names are PHPUnit's"
)]

mod add_live_attributes_subscriber_test;
mod as_live_component_test;
mod batch_action_controller_test;
mod browser;
mod component_with_form_test;
mod component_with_form_unit_test;
mod data_model_props_subscriber_test;
mod defer_live_component_subscriber_functional_test;
mod defer_live_component_subscriber_test;
mod dehydrated_props_test;
mod deterministic_twig_id_calculator_test;
mod doctrine_entity_hydration_extension_test;
mod download_components;
mod fingerprint_calculator_test;
mod fixture_components;
mod fixture_enums;
mod fixture_normalizers;
mod form_components;
mod foundry;
mod hydrator_integration_test;
mod interacts_with_live_components_test;
mod intercept_child_component_render_subscriber_functional_test;
mod kernel_components;
mod kernel_controllers;
mod kernel_recorded;
mod kernel_services;
mod live_action_named_like_mutator_test;
mod live_attributes_collection_test;
mod live_collection_trait_test;
mod live_collection_type_test;
mod live_component_configuration_test;
mod live_component_debug_command_test;
mod live_component_extension_asset_mapper_test;
mod live_component_extension_test;
mod live_component_extension_twig_test;
mod live_component_hydrator_kernel_test;
mod live_component_hydrator_test;
mod live_component_metadata_factory_integration_test;
mod live_component_metadata_factory_test;
mod live_component_metadata_factory_unit_test;
mod live_component_metadata_test;
mod live_component_pass_test;
mod live_component_runtime_kernel_test;
mod live_component_runtime_test;
mod live_component_stack_test;
mod live_component_subscriber_functional_test;
mod live_component_subscriber_test;
mod live_fixtures;
mod live_form_utility_test;
mod live_prop_inheritance_test;
mod live_prop_metadata_test;
mod live_prop_test;
mod live_prop_writer_test;
mod live_request_csrf_test;
mod live_responder_functional_test;
mod live_responder_test;
mod live_response_no_render_test;
mod live_response_remove_test;
mod live_response_test;
mod live_url_subscriber_test;
mod many_fields_form;
mod model_binding_parser_test;
mod named_functions_test;
mod request_initializer_subscriber_test;
mod request_props_extractor_test;
mod template_cache_warmer_test;
mod template_map;
mod template_map_test;
mod test_kernel;
mod testing_deterministic_id_twig_extension;
mod url_bound_props;
mod validatable_component_trait_test;
mod validating_component;

/// The fixture templates, compiled by the build script.
mod generated {
    include!(concat!(env!("OUT_DIR"), "/templates.rs"));
}
