<?php
// symfony/ux-inspector's tests/Fixtures/InspectorKernel.php, recorded by
// lib/twig_app_kernel.php as InspectorTest makes it first:
// new InspectorKernel('dev', true, $directory). (scripts/record.sh inspector-kernel)
//
// Output: crates/ux-inspector/tests/data/kernel.json

$name = 'inspector';
$namespace = 'Symfony\\UX\\Inspector';
$tmp = 'ux-inspector';
$kernels = ['InspectorKernel'];
$kernelNamespace = 'Symfony\\UX\\Inspector\\Tests\\Fixtures';
// The directory's cache and log directories are written ROOT/cache and ROOT/log.
$newKernel = static fn (string $class) => new $class('dev', true, sys_get_temp_dir().'/'.$tmp.'/'.bin2hex(random_bytes(16)));
require __DIR__.'/lib/twig_app_kernel.php';
