<?php
// symfony/ux-icons' TemplateIconFinder::icons() on the package's test
// fixtures (scripts/record.sh template-icon-finder).
//
// Cases:
// - "kernel": the Twig loader of the test kernel (tests/Fixtures/templates
//   as the main path, ux-twig-component's templates/ as the TwigComponent
//   and !TwigComponent namespaces) and tests/Fixtures/icons;
// - "chain": a ChainLoader of two FilesystemLoaders (the templates, then
//   ux-twig-component's) and an icon directory that does not exist;
// - "no_paths": a FilesystemLoader without paths and tests/Fixtures/icons.
//
// The names are written sorted: the order of the files a Finder gives is
// the file system's.
//
// Output: crates/ux-icons/tests/data/template_icon_finder.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/kernel-vendor/vendor/autoload.php';
// ux-icons is the root package of that install.
spl_autoload_register(static function (string $class): void {
    $prefix = 'Symfony\\UX\\Icons\\';
    if (str_starts_with($class, $prefix)) {
        require '/work/upstream/symfony/ux-icons/src/'.str_replace('\\', '/', substr($class, \strlen($prefix))).'.php';
    }
});

use Symfony\UX\Icons\Finder\TemplateIconFinder;
use Twig\Environment;
use Twig\Loader\ChainLoader;
use Twig\Loader\FilesystemLoader;

$package = '/work/upstream/symfony/ux-icons';
$templates = $package.'/tests/Fixtures/templates';
$icons = $package.'/tests/Fixtures/icons';
$components = '/work/upstream/kernel-vendor/vendor/symfony/ux-twig-component/templates';

$names = static function (Environment $twig, string $iconDirectory): array {
    $found = iterator_to_array((new TemplateIconFinder($twig, $iconDirectory))->icons(), false);
    sort($found, \SORT_STRING);

    return $found;
};

$kernel = new FilesystemLoader([], $package);
$kernel->addPath($components, 'TwigComponent');
$kernel->addPath($components, '!TwigComponent');
$kernel->addPath($templates);

$chain = new ChainLoader([new FilesystemLoader([$templates]), new FilesystemLoader([$components])]);

echo json_encode([
    'kernel' => $names(new Environment($kernel), $icons),
    'chain' => $names(new Environment($chain), $package.'/tests/Fixtures/no-such-directory'),
    'no_paths' => $names(new Environment(new FilesystemLoader()), $icons),
], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES)."\n";
