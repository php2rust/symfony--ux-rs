<?php
// What upstream's tests/Form/DropzoneTypeTest.php renders, on its
// TwigAppKernel and the install of the kernel recorder
// (oracle/dropzone-kernel/composer.json, upstream/dropzone-kernel-vendor):
// each of its forms and templates. (scripts/record.sh dropzone-form)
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

$render = static function (string $template, string $child, array $options, array $context = []): string {
    $kernel = new TwigAppKernel('test', true);
    $kernel->boot();
    $container = $kernel->getContainer()->get('test.service_container');
    $form = $container->get(FormFactoryInterface::class)->createBuilder()
        ->add($child, DropzoneType::class, $options)
        ->getForm();

    return $container->get(Environment::class)->render($template, ['form' => $form->createView()] + $context);
};

echo json_encode([
    'testRenderForm' => $render('dropzone_form.html.twig', 'photo', ['attr' => ['data-controller' => 'mydropzone']]),
    'testRenderFormMultiple' => $render('dropzone_form.html.twig', 'photos', ['multiple' => true]),
    'testRenderFormMultipleWithMaxFiles' => $render('dropzone_form.html.twig', 'photos', ['multiple' => true, 'max_files' => 5]),
    'testRenderFormMultipleWithPreviewItemTemplate' => $render('dropzone_form_preview_item_template.html.twig', 'photos', ['multiple' => true]),
    'testRenderContainerAttr' => $render('dropzone_container_attr.html.twig', 'photo', ['multiple' => true, 'max_files' => 2]),
    'testRenderTranslatedRemoveLabel' => $render('dropzone_form.html.twig', 'photo', ['translation_domain' => 'dropzone_test']),
    'testRenderWithoutRejectMessages' => $render('dropzone_form.html.twig', 'photo', ['accept_message' => false, 'max_files_message' => false]),
    'testRenderPlaceholderPassedToTheWidget' => $render('dropzone_widget.html.twig', 'photo', [], ['variables' => ['attr' => ['placeholder' => 'Drop here', 'data-controller' => 'other', 'class' => 'custom']]]),
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
