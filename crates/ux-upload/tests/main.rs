//! The tests, built as one binary: each `tests/**/*.rs` file is a module;
//! the shared helpers are here.
//!
//! Upstream: none

#![allow(
    clippy::disallowed_types,
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, services are shared (Arc), and test names are PHPUnit's"
)]

mod bundle;
mod documentation;
mod functional;
mod helpers;
mod kernel_controller;
mod test_kernel;

mod fixtures {
    pub mod profile_type;
    pub mod request_header_upload_context_resolver;
}

mod generated {
    include!(concat!(env!("OUT_DIR"), "/templates.rs"));
}

mod rendering {
    mod form_theme_rendering_test;
}

mod command {
    mod cleanup_command_test;
}
mod concurrent_chunk_write_test;
mod controller {
    mod upload_controller_test;
}
mod event {
    mod upload_events_test;
}
mod event_listener {
    mod file_validation_listener_test;
}
mod form {
    mod file_type_replacement_test;
    mod upload_type_test;
}
mod exception {
    mod upload_session_not_found_exception_test;
}
#[cfg(feature = "live-component")]
mod live_component {
    mod component_with_upload_trait_test;
    mod attribute {
        mod upload_target_test;
    }
}
mod policy {
    mod upload_policy_signer_test;
}
mod routing {
    mod upload_route_loader_test;
}
mod security {
    mod anonymous_upload_context_resolver_test;
    mod symfony_security_upload_context_resolver_test;
    mod upload_context_test;
}
mod storage {
    mod abstract_storage_test;
    mod flysystem_storage_test;
    mod local_storage_test;
    mod storage_contract_test;
}
mod test {
    mod test_upload_context_resolver_test;
    mod uploaded_file_factory_test;
}
mod token {
    mod resume_token_handler_test;
    mod upload_token_handler_test;
}
mod upload {
    mod pending_upload_test;
    mod upload_progress_test;
    mod uploaded_file_access_test;
    mod uploaded_file_test;
}
mod uploaded_file_golden_path_test;
mod uploader_test;
mod url {
    mod symfony_upload_url_generator_test;
}
mod util {
    mod size_parser_test;
}
