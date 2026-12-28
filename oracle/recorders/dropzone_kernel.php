<?php
// symfony/ux-dropzone's tests/Kernel/EmptyAppKernel.php,
// FrameworkAppKernel.php and TwigAppKernel.php, recorded by
// lib/twig_app_kernel.php. (scripts/record.sh dropzone-kernel)
//
// Output: crates/ux-dropzone/tests/data/kernel.json

$name = 'dropzone';
$namespace = 'Symfony\\UX\\Dropzone';
$tmp = 'dropzone_bundle';
$translationDirs = ['symfony/form/Resources/translations', 'symfony/validator/Resources/translations'];
$kernels = ['EmptyAppKernel', 'FrameworkAppKernel', 'TwigAppKernel'];
require __DIR__.'/lib/twig_app_kernel.php';
