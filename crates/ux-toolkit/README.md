<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Toolkit

Private workspace crate: a port of `symfony/ux-toolkit` v3.9.1 (`9ca6d901`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The package ships kits of Twig components (Bootstrap, shadcn, Flowbite,
common) and installs their recipes into an application: a registry finds
a kit (in the package or on GitHub), the installer copies a recipe's
files and resolves its dependencies, and console commands install,
debug, lint and create kits. It also renders the recipes' documentation
(Markdown through league/commonmark, with its own extensions) and wires a
preview of kits into AssetMapper, Tailwind and the importmap.

The kits, the package's templates and its JSON schemas are copied from
upstream (`kits/`, `templates/`, `schema-kit-*.json`); the PNG screenshots
are left out (no binary files).

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `Assert`, `File`, the dependencies (`ConstraintVersion`, `DependencyParser`, importmap, npm, PHP and recipe dependencies) | `src/Assert.php`, `src/File.php`, `src/Dependency/*.php` | AssertTest (27), FileTest (9), ConstraintVersionTest (3), DependencyParserTest (6), ImportmapPackageDependencyTest (3), NpmPackageDependencyTest (2), PhpPackageDependencyTest (2), RecipeDependencyTest (1) |
| Kits and recipes: `Kit`, `KitManifest`, `KitFactory`, `KitSynchronizer`, `KitContextRunner`, `Recipe`, `RecipeManifest`, `RecipeSynchronizer` | `src/Kit/*.php`, `src/Recipe/*.php` | KitTest (6), KitManifestTest (13), KitFactoryTest (4), KitSynchronizerTest (1), KitContextRunnerTest (1), KitPreviewAssetsTest (3), RecipeTest (13), RecipeManifestTest (24), RecipeSynchronizerTest (1) |
| Lint: `KitLinter`, its 13 checkers, `LintReport`, `LintIssue` | `src/Kit/Lint/**/*.php` | KitLinterTest (10), ComponentDocCheckerTest (11), StimulusControllerDocCheckerTest (8), DocCheckerTest (1), DocHeadingLevelCheckerTest (1), CopyFilesOverwriteCheckerTest (2), CopyFilesPlaceholderCheckerTest (1) |
| Component docs: `ComponentDocParser`, `PropsDeclarationParser`, `PhpStanTypeValidator` (phpstan/phpdoc-parser port), the Stimulus controller doc parser and source | `src/Component/*.php` | ComponentDocParserTest (7), PropsDeclarationParserTest (10), PhpStanTypeValidatorTest (2), StimulusControllerTest (4), StimulusControllerSourceTest (10), StimulusControllerDocParserTest (6) |
| Installer: `Installer`, `Pool`, `PoolResolver`, `DiffHighlighter`, `InstallationReport`, `InstallationDirectories`, `ComponentNameRewriter`, `StimulusIdentifierRewriter` | `src/Installer/*.php` | InstallerTest (16), PoolTest (11), PoolResolverTest (4), DiffHighlighterTest (9), InstallationDirectoriesTest (12), ComponentNameRewriterTest (5), StimulusIdentifierRewriterTest (7), SubDirectoryInstallationTest (1; one case per kit) |
| Registries: `LocalRegistry`, `GitHubRegistry` (zip download through symfony/http-client), `RegistryFactory` | `src/Registry/*.php` | LocalRegistryTest (3), GitHubRegistryTest (2), RegistryFactoryTest (2) |
| Commands: `ux:install`, `ux:toolkit:debug-kit`, `ux:toolkit:lint-kit`, `ux:toolkit:create-kit` | `src/Command/*.php` | InstallCommandTest (20), DebugKitCommandTest (3), LintKitCommandTest (3), CreateKitCommandTest (1); `installCommandIsAService`: the configured directories reach `ux:install` |
| Markdown (league/commonmark port): `CodeOptions`, the alert, popover, tabs, code preview and fenced code preview extensions, `PreviewTabsBuilder`, the `@UXToolkit/markdown` templates | `src/Markdown/**/*.php`, `templates/markdown/*` | AlertExtensionTest (2), PopoverExtensionTest (1), TabsExtensionTest (1), CodeOptionsTest (8), CodePreviewExtensionTest (2), FencedCodePreviewExtensionTest (4), PreviewTabsBuilderTest (2) |
| Docs: `MdTwigConverter`, `InlineExamplesConverter`, `RecipeDocRenderer` | `src/Doc/*.php` | MdTwigConverterTest (2), InlineExamplesConverterTest (2), RecipeDocRendererTest (7), AllRecipesDocRenderTest (1) |
| Preview: `PreviewKitRegistry`, `PreviewAssetsGenerator`, `PreviewImportMapConfigReader`, `PreviewAssetsCacheWarmer`, `PreviewFilesResource`, `PreviewImportAliasCompiler`, `PreviewPass` | `src/Preview/*.php`, `src/DependencyInjection/PreviewPass.php` | PreviewKitRegistryTest (3), PreviewAssetsGeneratorTest (10), PreviewImportAliasCompilerTest (2), PreviewImportMapConfigReaderTest (5), PreviewPassTest (3) |
| `UXToolkitBundle` (configuration, `prependExtension()`: the previewed kits' AssetMapper paths and excluded patterns, `loadExtension()`), `config/services.php`, `config/preview.php`, the run-time services of a booted container (`dependency_injection::service_objects`, `dependency_injection::asset_mapper_objects`) | `src/UXToolkitBundle.php`, `config/*.php` | UXToolkitBundleTest (8), PreviewWiringTest (17, on upstream's `PreviewKernel` recorded by `scripts/record.sh toolkit-preview-kernel`) |
| Every kit's components render as in PHP | `kits/**` | ComponentsRenderingTest (1,821 snapshots), CalendarLocaleRenderingTest (2), DialogContentRenderingTest (2), MessageScrollerButtonRenderingTest (2), ProgressRenderingTest (1), TooltipContentRenderingTest (1), on upstream's test `Kernel` recorded by `scripts/record.sh toolkit-kernel` |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| AssetMapper services | FrameworkBundle makes `asset_mapper`, its repository, factories, compilers and config readers | symfony-rs has no run-time constructors for them: the application gives the objects. The preview's services read the importmap config reader and the remote package storage as `asset_mapper_objects::{ImportMapConfigObject, RemotePackageStoreObject}`; the preview test kernel (`tests/preview/preview_kernel.rs`) builds the chain on the `symfony-asset-mapper` crate | symfony-rs builds AssetMapper only at compile time |
| `PreviewImportMapConfigReader` | extends `ImportMapConfigReader` | a decorator over the `ImportMapConfig` trait; it ignores the parent's config path and storage, which upstream never uses | Rust has no class inheritance |
| Twig's undefined callbacks | TwigExtraBundle registers `registerUndefined*Callback()` in debug | the test kernel removes those calls; an unknown filter, function or tag has no "composer require" hint | symfony-twig-bridge's environment has no such methods |
| The bundle's path | `dirname(__DIR__)` of the installed package | this crate's directory, or the path given to `UxToolkitBundle::at()` | the port has no package directory on disk |
