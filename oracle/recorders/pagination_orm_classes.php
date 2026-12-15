<?php
// Describes the entities of symfony/ux-pagination's tests/Fixtures/Entity
// (Author, Book, Category) in the format of php2rust-doctrine-orm's model
// recorder (lib/orm_classes.php), each with its file: the ORM's attribute
// driver of EntityManagerFactory finds the entities of a directory by the
// files of the declared classes. symfony_doctrine_bridge's
// test::recorded_classes::declare() declares them on the Rust side.
//
// Run with scripts/record.sh pagination-orm-classes.
// Output: crates/ux-pagination/tests/data/orm_classes.json

namespace {
    ini_set('display_errors', 'stderr');
    error_reporting(E_ALL);
    require '/work/upstream/pagination-orm-vendor/vendor/autoload.php';
    require __DIR__.'/lib/typed.php';
    require __DIR__.'/lib/orm_classes.php';

    $root = '/work/upstream/symfony/ux-pagination/';
    $prefix = 'Symfony\\UX\\Pagination\\Tests\\Fixtures\\Entity\\';
    spl_autoload_register(static function (string $class) use ($root, $prefix): void {
        if (str_starts_with($class, $prefix)) {
            $file = $root.'tests/Fixtures/Entity/'.substr($class, strlen($prefix)).'.php';
            if (is_file($file)) {
                require $file;
            }
        }
    });

    $names = [];
    foreach (glob($root.'tests/Fixtures/Entity/*.php') as $file) {
        $names[] = $prefix.basename($file, '.php');
    }
    sort($names);

    echo json_encode([
        'php' => PHP_VERSION,
        'classes' => array_map(
            static fn (array $class): array => $class + ['file' => substr((new ReflectionClass($class['name']))->getFileName(), strlen('/work/upstream/symfony/ux-pagination/'))],
            describe_ordered($names),
        ),
    ], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
}
