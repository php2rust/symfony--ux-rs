<?php
// symfony/ux-autocomplete's tests/Fixtures/Kernel.php without MakerBundle
// (lib/autocomplete_kernel.php), with forms (the functional tests and
// the KernelTestCase tests without their own kernel) and without them
// (disableForms(): WiringTest and AutocompleteResultsExecutorTest).
// Built as upstream's tests build it: in the test environment with
// debug, on the install `composer install` gives in the package
// (oracle/autocomplete-kernel/composer.json, installed in
// upstream/autocomplete-kernel-vendor by scripts/record.sh), with
// ux-autocomplete loaded from upstream/symfony.
// (scripts/record.sh autocomplete-kernel)
//
// The checkout is mounted read-only, so the package is copied to
// /tmp/ux-autocomplete (the kernel's project directory, where it writes
// var/) and loaded from there.
//
// Records:
// - "versions" and "dev" as lib/twig_app_kernel.php records them;
// - "extensions": the loaded PHP extensions (FrameworkExtension asks
//   extension_loaded('session'));
// - "classes": every class PHP declared once the containers were
//   compiled and the classes of their services, the fixture entities and
//   factories were loaded (lib/declared_classes.php);
// - "containers": the compiled containers ("forms" and "no_forms"), as
//   XmlDumper writes them, and "errors": the class and message of a
//   compilation that throws (without forms, the wrapped autocompleters
//   of the fixture form types need "form.factory");
// - "cached_no_forms": whether the kernel without forms, booted after the
//   one with forms (as PHPUnit runs the tests), has "form.factory": it
//   loads the cached container;
// - "vendor_translations": the translation files of form and
//   security-core, with the contents of the English ones;
// - "orm_classes": the fixture entities in the format of
//   php2rust-doctrine-orm's model recorder (lib/orm_classes.php), for
//   the ORM's class and attribute registries.
//
// Paths are written from ROOT: the vendor directory is ROOT/vendor, the
// package ROOT/project.
//
// Output: crates/ux-autocomplete/tests/data/kernel.json

namespace {
    ini_set('display_errors', 'stderr');
    error_reporting(E_ALL);
    require '/work/upstream/autocomplete-kernel-vendor/vendor/autoload.php';
    require __DIR__.'/lib/declared_classes.php';
    require __DIR__.'/lib/orm_classes.php';

    use Composer\InstalledVersions;
    use Symfony\Component\DependencyInjection\Argument\ArgumentInterface;
    use Symfony\Component\DependencyInjection\ContainerBuilder;
    use Symfony\Component\DependencyInjection\Definition;
    use Symfony\Component\DependencyInjection\Dumper\XmlDumper;
    use Symfony\Component\Filesystem\Filesystem;
    use Symfony\UX\Autocomplete\Tests\Fixtures\Kernel;

    $project = '/tmp/ux-autocomplete';
    (new Filesystem())->remove($project);
    (new Filesystem())->mirror('/work/upstream/symfony/ux-autocomplete', $project);
    spl_autoload_register(static function (string $class) use ($project): void {
        $prefixes = [
            'Symfony\\UX\\Autocomplete\\Tests\\' => $project.'/tests/',
            'Symfony\\UX\\Autocomplete\\' => $project.'/src/',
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

    require __DIR__.'/lib/autocomplete_kernel.php';

    $root = static fn (string $s): string => str_replace(
        [$project, '/work/upstream/autocomplete-kernel-vendor/vendor'],
        ['ROOT/project', 'ROOT/vendor'],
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

    // phpunit.dist.xml's <env>.
    $databaseUrl = 'sqlite:///%kernel.project_dir%/var/data.db';
    foreach (simplexml_load_file($project.'/phpunit.dist.xml')->php->env ?? [] as $env) {
        if ('DATABASE_URL' === (string) $env['name']) {
            $databaseUrl = (string) $env['value'];
        }
    }
    $_SERVER['DATABASE_URL'] = $_ENV['DATABASE_URL'] = $databaseUrl;
    putenv('DATABASE_URL='.$databaseUrl);

    // The classes of the services, which the autoloader loads when a
    // request makes a service: declared here so that "classes" has them.
    $load = static function (mixed $value) use (&$load): void {
        if (is_array($value)) {
            array_walk($value, $load);
        } elseif ($value instanceof Definition) {
            $class = $value->getClass();
            // MakeAutocompleteField extends MakerBundle's AbstractMaker, which
        // is not installed.
        if (is_string($class) && !str_contains($class, '%') && !str_starts_with($class, 'Symfony\\UX\\Autocomplete\\Maker\\')) {
                class_exists($class) || interface_exists($class);
            }
            $load($value->getArguments());
            $load($value->getMethodCalls());
            $load($value->getProperties());
            $load($value->getFactory());
        } elseif ($value instanceof ArgumentInterface) {
            $load($value->getValues());
        }
    };

    $containers = [];
    $errors = [];
    foreach (['forms' => true, 'no_forms' => false] as $name => $forms) {
        $kernel = new Kernel('test', true);
        if (!$forms) {
            $kernel->disableForms();
        }
        $compile = \Closure::bind(static function (Kernel $kernel): ContainerBuilder {
            $kernel->initializeBundles();
            $container = $kernel->buildContainer();
            $container->compile();

            return $container;
        }, null, Kernel::class);
        try {
            $container = $compile($kernel);
        } catch (\Throwable $e) {
            $errors[$name] = ['class' => $e::class, 'message' => $root($e->getMessage())];
            continue;
        }
        $load($container->getDefinitions());
        $containers[$name] = $root((new XmlDumper($container))->dump());
    }

    // What PHPUnit runs: the functional tests boot the kernel with forms
    // first; the kernels of WiringTest and AutocompleteResultsExecutorTest
    // (disableForms()) then load the container that is in the cache
    // directory, as their configuration files did not change.
    (new Filesystem())->remove($project.'/var');
    $kernel = new Kernel('test', true);
    $kernel->boot();
    $kernel->shutdown();
    $kernel = new Kernel('test', true);
    $kernel->disableForms();
    $kernel->boot();
    $cached = [
        'form.factory' => $kernel->getContainer()->get('test.service_container')->has('form.factory'),
    ];
    $kernel->shutdown();

    // The fixture entities and factories, which Doctrine's mapping driver
    // and Foundry load when a test uses them.
    $orm = [];
    foreach (['Entity', 'Factory'] as $dir) {
        foreach (glob($project.'/tests/Fixtures/'.$dir.'/*.php') as $file) {
            $class = 'Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\'.$dir.'\\'.basename($file, '.php');
            class_exists($class) || interface_exists($class) || enum_exists($class);
            if ('Factory' !== $dir) {
                $orm[] = $class;
            }
        }
    }

    // The translation files of the vendor directory the translator lists
    // (form's and security-core's Resources/translations): their names,
    // and the contents of the English ones (the kernel's locale and
    // fallback, the only ones the translator reads).
    $vendorTranslations = [];
    foreach (['symfony/form/Resources/translations', 'symfony/security-core/Resources/translations'] as $dir) {
        foreach (glob('/work/upstream/autocomplete-kernel-vendor/vendor/'.$dir.'/*') as $file) {
            $vendorTranslations['ROOT/vendor/'.$dir.'/'.basename($file)] = str_contains(basename($file), '.en.') ? file_get_contents($file) : '';
        }
    }
    ksort($vendorTranslations);

    echo json_encode([
        'vendor_translations' => $vendorTranslations,
        'database_url' => $databaseUrl,
        'versions' => $versions,
        'dev' => $dev,
        'extensions' => get_loaded_extensions(),
        'classes' => declared_classes($root),
        'containers' => $containers,
        'errors' => $errors,
        'cached_no_forms' => $cached,
        'orm_classes' => array_map(
            static fn (array $class): array => $class + ['file' => $root((new ReflectionClass($class['name']))->getFileName())],
            describe_ordered($orm),
        ),
    ], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
}
