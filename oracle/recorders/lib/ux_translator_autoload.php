<?php
// Loads symfony/ux-translator (src/ and tests/) from upstream/, and the
// one PHPUnit class that its test classes extend (phpunit/phpunit is not
// in the recorders' install).

namespace PHPUnit\Framework {
    if (!class_exists(TestCase::class, false)) {
        abstract class TestCase
        {
        }
    }
}

namespace {
    $project = '/work/upstream/symfony/ux-translator';
    spl_autoload_register(static function (string $class) use ($project): void {
        foreach (['Symfony\\UX\\Translator\\Tests\\' => $project.'/tests/', 'Symfony\\UX\\Translator\\' => $project.'/src/'] as $prefix => $dir) {
            if (str_starts_with($class, $prefix)) {
                $file = $dir.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
                if (is_file($file)) {
                    require $file;
                }

                return;
            }
        }
    });
}
