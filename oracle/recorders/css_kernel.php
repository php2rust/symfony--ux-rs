<?php
// symfony/ux-css's tests/Fixtures/TestKernel.php (FrameworkBundle,
// TwigBundle, UXCssBundle and TwigComponentBundle), built as upstream's
// tests build it, on the install `composer install` gives in the package
// (oracle/css-kernel/composer.json, installed in upstream/css-kernel-vendor
// by scripts/record.sh), with ux-css loaded from upstream/symfony.
// (scripts/record.sh css-kernel)
//
// The checkout is mounted read-only, so the package is copied to
// /tmp/ux-css and loaded from there. The project directory of the kernel
// is /tmp/ux-css-project.
//
// Records:
// - "versions" and "dev" as lib/twig_app_kernel.php records them;
// - "classes": every class PHP declared once the kernels were booted,
//   answered a request and rendered a template (lib/declared_classes.php);
// - "extensions": the PHP extensions;
// - "definitions": the ux_css services before the container is optimized,
//   by the config of the kernel: class, arguments, tags, factory;
// - "template_iterator": the template iterator of ux_css.stylesheet_dumper
//   in the compiled container;
// - "tree": the reference of the ux_css configuration (YamlReferenceDumper).
//
// Paths are written from ROOT: the vendor directory is ROOT/vendor, the
// package ROOT/package, the project ROOT/project.
//
// Output: crates/ux-css/tests/data/kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/css-kernel-vendor/vendor/autoload.php';
require __DIR__.'/lib/declared_classes.php';

use Composer\InstalledVersions;
use Symfony\Component\Config\Definition\Dumper\YamlReferenceDumper;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Reference;
use Symfony\Component\DependencyInjection\Argument\ServiceClosureArgument;
use Symfony\Component\Filesystem\Filesystem;
use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpKernel\Kernel;
use Symfony\UX\Css\Tests\Fixtures\TestKernel;
use Symfony\UX\Css\Tests\Fixtures\TestLogger;

$package = '/tmp/ux-css';
$project = '/tmp/ux-css-project';
$files = new Filesystem();
$files->remove([$package, $project, '/tmp/ux-css-build']);
$files->mirror('/work/upstream/symfony/ux-css', $package);
$files->mkdir([$project.'/templates/components', $project.'/config']);
file_put_contents($project.'/templates/home.html.twig', "<p class=\"{{ css({ p: 'md' }) }}\"></p>");
file_put_contents($project.'/templates/components/Button.html.twig', '<button {{ attributes }}></button>');
spl_autoload_register(static function (string $class) use ($package): void {
    $prefixes = [
        'Symfony\\UX\\Css\\Tests\\' => $package.'/tests/',
        'Symfony\\UX\\Css\\' => $package.'/src/',
    ];
    foreach ($prefixes as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $dir.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }

            return;
        }
    }
});

$root = static fn (string $s): string => str_replace(
    [$project, $package, '/work/upstream/css-kernel-vendor/vendor'],
    ['ROOT/project', 'ROOT/package', 'ROOT/vendor'],
    $s,
);

$versions = [];
$dev = [];
foreach (InstalledVersions::getAllRawData() as $data) {
    foreach ($data['versions'] as $name => $package) {
        $versions[$name] = $package['version'] ?? null;
        if ($package['dev_requirement'] ?? false) {
            $dev[] = $name;
        }
    }
}
ksort($versions);
sort($dev);

$config = ['tokens' => ['spacing' => ['md' => '1rem']]];
$build = static fn (string $name): string => '/tmp/ux-css-build/'.$name;

// The kernels of the tests: with and without a project, in debug or not,
// and with the Twig components.
foreach ([
    new TestKernel($config, 'test', true, null, $build('plain')),
    new TestKernel($config, 'test', false, null, $build('plain-prod')),
    new TestKernel($config, 'test', true, $project, $build('project')),
    new TestKernel($config, 'test', false, $project, $build('project-prod')),
    new TestKernel($config, 'test', true, $project, $build('components'), true),
] as $i => $kernel) {
    $kernel->boot();
    $kernel->handle(Request::create('/'));
    $services = $kernel->getContainer()->get('test.service_container');
    $twig = $services->get('twig');
    $twig->createTemplate('{{ css({ p: size }) }}')->render(['size' => 'md']);
    if ($i > 1) {
        $services->get('asset_mapper')->getAsset('ux_css/styles.css');
    }
    if (4 === $i) {
        $twig->createTemplate('<twig:Button class="card" />')->render();
    }
    $kernel->shutdown();
}
class_exists(TestLogger::class);

$describe = static function (mixed $value) use (&$describe): mixed {
    return match (true) {
        $value instanceof ServiceClosureArgument => ['closure' => $describe($value->getValues()[0])],
        $value instanceof Reference => ['service' => (string) $value, 'invalid' => $value->getInvalidBehavior()],
        is_array($value) => array_map($describe, $value),
        default => $value,
    };
};
$load = \Closure::bind(static function (TestKernel $kernel): ContainerBuilder {
    $kernel->initializeBundles();
    $container = $kernel->buildContainer();
    $bundle = $kernel->getBundle('UXCssBundle');
    $loaded = new ContainerBuilder(new \Symfony\Component\DependencyInjection\ParameterBag\ParameterBag($container->getParameterBag()->all()));
    $bundle->getContainerExtension()->load($container->getExtensionConfig('ux_css') ?: [$kernel->uxCssConfig], $loaded);

    return $loaded;
}, null, TestKernel::class);

$definitions = [];
foreach ([
    'debug' => new TestKernel($config, 'test', true, null, $build('load-debug')),
    'prod' => new TestKernel($config + ['strict_tokens' => false], 'test', false, null, $build('load-prod')),
    'static' => new TestKernel($config + ['static_css' => ['css' => [['properties' => ['p' => ['*']], 'conditions' => ['hover']]]]], 'test', false, null, $build('load-static')),
] as $name => $kernel) {
    foreach ($load($kernel)->getDefinitions() as $id => $definition) {
        if ('service_container' !== $id) {
            $definitions[$name][$id] = [
                'class' => $definition->getClass(),
                'factory' => $definition->getFactory(),
                'arguments' => $describe($definition->getArguments()),
                'tags' => $definition->getTags(),
            ];
        }
    }
}

$container = (\Closure::bind(static function (Kernel $kernel): ContainerBuilder {
    $kernel->initializeBundles();
    $container = $kernel->buildContainer();
    $container->compile();

    return $container;
}, null, Kernel::class))(new TestKernel($config, 'test', true, $project, $build('compiled')));
$dumper = $container->getDefinition('ux_css.stylesheet_dumper');

$extension = (new Symfony\UX\Css\UXCssBundle())->getContainerExtension();
$tree = (new YamlReferenceDumper())->dump($extension->getConfiguration([], new ContainerBuilder(new \Symfony\Component\DependencyInjection\ParameterBag\ParameterBag(['kernel.debug' => true]))));

echo $root(json_encode([
    'versions' => $versions,
    'dev' => $dev,
    // without the classes of the compiled containers and templates, whose
    // names change
    'classes' => array_values(array_filter(
        declared_classes($root),
        static fn (array $class): bool => 1 !== preg_match('/^(Container\w{7}\\\\|__TwigTemplate_|Symfony_UX_Css_Tests_)/', $class['name']),
    )),
    'extensions' => get_loaded_extensions(),
    'definitions' => $definitions,
    'template_iterator' => $describe($dumper->getArgument(3)),
    'tree' => $tree,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR)), "\n";
