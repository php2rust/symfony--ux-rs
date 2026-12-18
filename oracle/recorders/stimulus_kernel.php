<?php
// symfony/stimulus-bundle's test kernels, recorded by
// lib/twig_app_kernel.php as the tests make them:
// tests/fixtures/StimulusTestKernel.php as WebTestCase boots it
// (new StimulusTestKernel('test', true)) and
// tests/StimulusIntegrationTestKernel.php (new
// StimulusIntegrationTestKernel(), the "test" environment with debug).
// StimulusTestKernel's cache and log directories are under its project
// directory (tests/fixtures/var), which is read-only here: the recorder
// makes it as a subclass whose directories are under sys_get_temp_dir().
// (scripts/record.sh stimulus-kernel)
//
// Output: crates/stimulus-bundle/tests/data/kernel.json

$name = 'stimulus';
$namespace = 'Symfony\\UX\\StimulusBundle';
$project = '/work/upstream/symfony/stimulus-bundle';
$tmp = 'sf_ux_stimulus_tests';
$kernelNamespace = 'Symfony\\UX\\StimulusBundle\\Tests';
$kernels = ['fixtures\\StimulusTestKernel', 'StimulusIntegrationTestKernel'];
$newKernel = static function (string $class) use ($tmp): object {
    if (str_ends_with($class, '\\StimulusIntegrationTestKernel')) {
        return new $class();
    }
    $suffix = bin2hex(random_bytes(8)).'.0';

    return new class('test', true, sys_get_temp_dir().'/'.$tmp, $suffix) extends Symfony\UX\StimulusBundle\Tests\fixtures\StimulusTestKernel {
        public function __construct(string $environment, bool $debug, private string $dir, private string $suffix)
        {
            parent::__construct($environment, $debug);
        }

        public function getCacheDir(): string
        {
            return $this->dir.'/cache_'.$this->suffix;
        }

        public function getLogDir(): string
        {
            return $this->dir.'/logs_'.$this->suffix;
        }
    };
};
require __DIR__.'/lib/twig_app_kernel.php';
