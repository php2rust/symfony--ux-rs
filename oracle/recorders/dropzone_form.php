<?php
// What upstream's tests/Form/DropzoneTypeTest.php renders, on its
// TwigAppKernel and the install of the kernel recorder
// (oracle/dropzone-kernel/composer.json, upstream/dropzone-kernel-vendor):
// `dropzone_form.html.twig` with each test's form. testRenderForm's
// expected string has no blank lines, but PHP renders the blank lines of
// templates/form_theme.html.twig, so the port's test compares with this
// recording. (scripts/record.sh dropzone-form)
//
// Output: crates/ux-dropzone/tests/data/dropzone_form.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/dropzone-kernel-vendor/vendor/autoload.php';

use Symfony\Component\Form\FormFactoryInterface;
use Symfony\UX\Dropzone\Form\DropzoneType;
use Symfony\UX\Dropzone\Tests\Kernel\TwigAppKernel;
use Twig\Environment;

$project = '/work/upstream/symfony/ux-dropzone';
spl_autoload_register(static function (string $class) use ($project): void {
    foreach (['Symfony\\UX\\Dropzone\\Tests\\' => $project.'/tests/', 'Symfony\\UX\\Dropzone\\' => $project.'/src/'] as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $dir.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }

            return;
        }
    }
});

$render = static function (string $child, array $options): string {
    $kernel = new TwigAppKernel('test', true);
    $kernel->boot();
    $container = $kernel->getContainer()->get('test.service_container');
    $form = $container->get(FormFactoryInterface::class)->createBuilder()
        ->add($child, DropzoneType::class, $options)
        ->getForm();

    return $container->get(Environment::class)->render('dropzone_form.html.twig', ['form' => $form->createView()]);
};

echo json_encode([
    'testRenderForm' => $render('photo', ['attr' => ['data-controller' => 'mydropzone']]),
    'testRenderFormMultiple' => $render('photos', ['multiple' => true]),
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
