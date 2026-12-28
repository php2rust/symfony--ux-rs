//! Upstream: symfony/ux-toolkit tests/Preview/PreviewImportAliasCompilerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the asset mapper gives its assets as Arc"
)]

use std::iter;
use std::sync::Arc;

use rstest::rstest;
use symfony_asset_mapper::compiler::AssetCompilerInterface;
use symfony_asset_mapper::exception::Result;
use symfony_asset_mapper::{AssetMapperInterface, Assets, MappedAsset};
use symfony_ux_toolkit::preview::{ImportMapAliases, PreviewImportAliasCompiler};

/// `$this->createStub(AssetMapperInterface::class)`.
struct AssetMapperStub;

impl AssetMapperInterface for AssetMapperStub {
    fn get_asset(&self, _logical_path: &[u8]) -> Result<Option<Arc<MappedAsset>>> {
        Ok(None)
    }

    fn all_assets(&self) -> Assets<'_> {
        Box::new(iter::empty())
    }

    fn get_asset_from_source_path(&self, _source_path: &[u8]) -> Result<Option<Arc<MappedAsset>>> {
        Ok(None)
    }

    fn get_public_path(&self, _logical_path: &[u8]) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

/// `new PreviewImportAliasCompiler(['flowbite-4' => ['flowbite' => 'flowbite-4']])`.
fn compiler() -> PreviewImportAliasCompiler {
    PreviewImportAliasCompiler::new(ImportMapAliases::from([(
        "flowbite-4".to_owned(),
        [("flowbite".to_owned(), "flowbite-4".to_owned())].into(),
    )]))
}

#[rstest]
#[case::script_of_an_aliasing_kit("@symfony/ux-toolkit/kits/flowbite-4/kit.js", true)]
#[case::controller_of_an_aliasing_kit(
    "@symfony/ux-toolkit/kits/flowbite-4/modal/assets/controllers/modal_controller.js",
    true
)]
#[case::script_of_another_kit("@symfony/ux-toolkit/kits/flowbite-5/kit.js", false)]
#[case::generated_entrypoint_of_an_aliasing_kit(
    "@symfony/ux-toolkit/preview/ux-toolkit-flowbite-4.js",
    false
)]
#[case::application_script("app.js", false)]
fn testSupportsOnlyTheScriptsOfKitsWithAliases(#[case] logical_path: &str, #[case] expected: bool) {
    assert_eq!(
        compiler().supports(&MappedAsset::new(logical_path)),
        expected
    );
}

#[test]
fn testRewritesTheImportsOfAliasedPackages() {
    let asset = MappedAsset::new("@symfony/ux-toolkit/kits/flowbite-4/kit.js");
    let content = r#"import 'flowbite';
import { Modal } from "flowbite";
import { Controller } from '@hotwired/stimulus';
import { Datepicker } from 'flowbite/lib/esm/datepicker.js';
const { Dropdown } = await import('flowbite');"#;

    let compiled = compiler()
        .compile(content.as_bytes(), &asset, &AssetMapperStub)
        .unwrap();

    let expected = r#"import 'flowbite-4';
import { Modal } from "flowbite-4";
import { Controller } from '@hotwired/stimulus';
import { Datepicker } from 'flowbite/lib/esm/datepicker.js';
const { Dropdown } = await import('flowbite-4');"#;
    assert_eq!(String::from_utf8(compiled).unwrap(), expected);
}
