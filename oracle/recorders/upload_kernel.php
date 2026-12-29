<?php
// The kernels of symfony/ux-upload's tests: tests/Fixtures/Kernel.php,
// tests/Rendering/RenderingKernel.php and the kernel of
// UXUploadBundleExtensionTest (with and without SecurityBundle), on the
// install `composer install` gives in the package
// (oracle/upload-kernel/composer.json, installed in
// upstream/upload-kernel-vendor by scripts/record.sh), with ux-upload
// loaded from upstream/symfony. (scripts/record.sh upload-kernel)
//
// The checkout is mounted read-only, so the package is copied to
// /tmp/ux-upload and loaded from there.
//
// Records:
// - "versions" and "dev" as lib/twig_app_kernel.php records them;
// - "classes": every class PHP declared once the kernels were booted, a
//   form was rendered and a file was sent (lib/declared_classes.php);
// - "definitions": what loadExtension() registers, by the config of the
//   bundle: class, factory, arguments, tags, public, autowired; and the
//   aliases;
// - "tree": the reference of the ux_upload configuration
//   (XmlReferenceDumper);
// - "renderings": the options of a field and its HTML, with the tokens
//   written as CSRF and POLICY;
// - "translations": the messages of the catalogues, by locale;
// - "vendor_translations": the translation files of form, validator and
//   security-core, with the contents of the English ones;
// - "extensions": the PHP extensions.
//
// Paths are written from ROOT: the vendor directory is ROOT/vendor, the
// package ROOT/package.
//
// Output: crates/ux-upload/tests/data/kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
$package = '/tmp/ux-upload';
$loader = require '/work/upstream/upload-kernel-vendor/vendor/autoload.php';
require __DIR__.'/lib/declared_classes.php';

use Composer\InstalledVersions;
use Symfony\Bundle\FrameworkBundle\FrameworkBundle;
use Symfony\Bundle\FrameworkBundle\Kernel\MicroKernelTrait;
use Symfony\Bundle\SecurityBundle\SecurityBundle;
use Symfony\Bundle\TwigBundle\TwigBundle;
use Symfony\Component\Config\Definition\Dumper\XmlReferenceDumper;
use Symfony\Component\DependencyInjection\Argument\AbstractArgument;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Loader\Configurator\ContainerConfigurator;
use Symfony\Component\DependencyInjection\ParameterBag\ParameterBag;
use Symfony\Component\DependencyInjection\Reference;
use Symfony\Component\Filesystem\Filesystem;
use Symfony\Component\Form\FormFactoryInterface;
use Symfony\Component\HttpFoundation\File\UploadedFile;
use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\RequestStack;
use Symfony\Component\HttpFoundation\Session\Session;
use Symfony\Component\HttpFoundation\Session\Storage\MockArraySessionStorage;
use Symfony\Component\HttpKernel\Kernel as BaseKernel;
use Symfony\Component\Routing\Loader\Configurator\RoutingConfigurator;
use Symfony\Component\Translation\Loader\XliffFileLoader;
use Symfony\UX\Upload\Form\UploadType;
use Symfony\UX\Upload\Security\UploadContextResolverInterface;
use Symfony\UX\Upload\Storage\StorageInterface;
use Symfony\UX\Upload\Tests\Fixtures\Form\DocumentData;
use Symfony\UX\Upload\Tests\Fixtures\Form\ProfileType;
use Symfony\UX\Upload\Tests\Fixtures\Kernel;
use Symfony\UX\Upload\Tests\Rendering\RenderingKernel;
use Symfony\UX\Upload\UploaderInterface;
use Symfony\UX\Upload\UXUploadBundle;

$files = new Filesystem();
$files->remove($package);
$files->mirror('/work/upstream/symfony/ux-upload', $package);
$loader->addPsr4('Symfony\\UX\\Upload\\Tests\\', $package.'/tests/');
$loader->addPsr4('Symfony\\UX\\Upload\\', $package.'/src/');

$root = static fn (string $s): string => str_replace(
    [$package, '/work/upstream/upload-kernel-vendor/vendor'],
    ['ROOT/package', 'ROOT/vendor'],
    $s,
);

/** The kernel of UXUploadBundleExtensionTest. */
final class ExtensionKernel extends BaseKernel
{
    use MicroKernelTrait;

    public function __construct(private string $name, private array $config, private bool $security)
    {
        parent::__construct('test', false);
    }

    public function registerBundles(): iterable
    {
        yield new FrameworkBundle();
        yield new TwigBundle();
        if ($this->security) {
            yield new SecurityBundle();
        }
        yield new UXUploadBundle();
    }

    protected function configureContainer(ContainerConfigurator $container): void
    {
        $container->extension('framework', [
            'secret' => 'S0CRET',
            'http_method_override' => false,
            'test' => true,
            'lock' => 'flock',
            'csrf_protection' => true,
            'session' => ['storage_factory_id' => 'session.storage.factory.mock_file'],
            'rate_limiter' => ['ux_upload_init' => ['policy' => 'sliding_window', 'limit' => 1, 'interval' => '1 minute']],
        ]);
        if ($this->security) {
            $container->extension('security', [
                'providers' => ['users' => ['memory' => []]],
                'firewalls' => ['main' => ['security' => false]],
            ]);
        }
        $container->extension('ux_upload', $this->config);
        $container->services()
            ->alias('test.form_factory', FormFactoryInterface::class)->public()
            ->alias('test.uploaders', 'ux_upload.uploaders')->public()
            ->alias('test.cleanup_command', 'ux_upload.command.cleanup')->public();
    }

    protected function configureRoutes(RoutingConfigurator $routes): void
    {
        $routes->import('@UXUploadBundle/config/routes.php');
    }

    public function getProjectDir(): string
    {
        return '/tmp/ux-upload';
    }

    public function getCacheDir(): string
    {
        return '/tmp/ux-upload-ext/'.$this->name;
    }

    public function getLogDir(): string
    {
        return '/tmp/ux-upload-ext-log/'.$this->name;
    }
}

$versions = [];
$dev = [];
foreach (InstalledVersions::getAllRawData() as $data) {
    foreach ($data['versions'] as $name => $installed) {
        $versions[$name] = $installed['version'] ?? null;
        if ($installed['dev_requirement'] ?? false) {
            $dev[] = $name;
        }
    }
}
ksort($versions);
sort($dev);

// tests/Fixtures/Kernel.php: a form is rendered and sent.
foreach (['test', 'anonymous_disabled'] as $environment) {
    foreach ([true, false] as $debug) {
        $kernel = new Kernel($environment, $debug);
        $kernel->boot();
        $page = $kernel->handle(Request::create('/profile'), catch: false);
        200 === $page->getStatusCode() || throw new RuntimeException((string) $page->getContent());
        $kernel->handle(Request::create('/profile', 'POST', ['profile' => ['age' => '3', 'document' => '{x']]), catch: false);
        file_put_contents('/tmp/upload.txt', 'data');
        $kernel->handle(Request::create('/_ux/upload', 'POST', ['filename' => 'a.txt'], [], ['file' => new UploadedFile('/tmp/upload.txt', 'a.txt', 'text/plain', test: true)]));
        $kernel->handle(Request::create('/_ux/upload/init', 'POST', content: '{}'));
        $services = $kernel->getContainer()->get('test.service_container');
        $services->get(UploadContextResolverInterface::class);
        $services->get(StorageInterface::class);
        $services->get('uri_signer');
        $kernel->shutdown();
    }
}
class_exists(DocumentData::class);
class_exists(ProfileType::class);

// UXUploadBundleExtensionTest: the services that the tests ask for.
$config = ['allow_anonymous' => true, 'rate_limiter' => 'limiter.ux_upload_init', 'uploaders' => ['media' => ['chunk_size' => '1M']]];
foreach ([false, true] as $security) {
    $kernel = new ExtensionKernel($security ? 'security' : 'plain', $config, $security);
    $kernel->boot();
    $container = $kernel->getContainer();
    $services = $container->get('test.service_container');
    $request = Request::create('/form');
    $request->setSession(new Session(new MockArraySessionStorage()));
    $services->get(RequestStack::class)->push($request);
    $container->get('test.form_factory')->create(UploadType::class)->createView();
    $container->get('test.uploaders')->get('media')->getConfig();
    $container->get('test.cleanup_command');
    $container->get(UploaderInterface::class);
    $container->get(UploadContextResolverInterface::class);
    $container->get('ux_upload.controller.upload');
    $kernel->shutdown();
}

$describe = static function (mixed $value) use (&$describe): mixed {
    return match (true) {
        $value instanceof Reference => ['service' => (string) $value, 'invalid' => $value->getInvalidBehavior()],
        $value instanceof AbstractArgument => ['abstract' => $value->getText()],
        is_array($value) => array_map($describe, $value),
        default => $value,
    };
};

$bundles = ['TwigBundle' => TwigBundle::class];
$definitions = [];
foreach ([
    'default' => [[], $bundles],
    'security' => [[], $bundles + ['SecurityBundle' => SecurityBundle::class]],
    'options' => [[
        'temp_dir' => '/tmp/chunks',
        'completed_prefix' => 'done',
        'chunk_size' => '1M',
        'parallel_chunks' => 5,
        'signature_expiry' => 60,
        'form_token_ttl' => 120,
        'completed_ttl' => 90,
        'max_pending_per_owner' => 7,
        'compression' => true,
        'integrity_algorithm' => 'sha512',
        'max_size' => '2M',
        'allowed_types' => ['image/*'],
        'allow_anonymous' => true,
        'rate_limiter' => 'limiter.ux_upload_init',
        'local_storage' => ['directory' => '/srv/uploads'],
        'uploaders' => [
            'same' => [],
            'other' => [
                'max_size' => 0,
                'allowed_types' => [],
                'chunk_size' => '64K',
                'parallel_chunks' => 1,
                'compression' => false,
                'integrity_algorithm' => 'sha256',
                'completed_ttl' => 60,
                'max_pending_per_owner' => 1,
            ],
        ],
    ], $bundles],
    'distributed' => [['storage' => 'flysystem', 'flysystem_service' => 'app.files', 'deployment' => 'distributed', 'shared_lock' => true], []],
] as $name => [$options, $active]) {
    $container = new ContainerBuilder(new ParameterBag([
        'kernel.bundles' => $active,
        'kernel.environment' => 'test',
        'kernel.debug' => false,
        'kernel.build_dir' => '/tmp/build',
        'kernel.project_dir' => '/tmp/project',
    ]));
    (new UXUploadBundle())->getContainerExtension()->load([$options], $container);
    foreach ($container->getDefinitions() as $id => $definition) {
        if ('service_container' !== $id) {
            $definitions[$name]['services'][$id] = [
                'class' => $definition->getClass(),
                'arguments' => $describe($definition->getArguments()),
                'tags' => $definition->getTags(),
                'public' => $definition->isPublic(),
                'autowired' => $definition->isAutowired(),
            ];
        }
    }
    foreach ($container->getAliases() as $id => $alias) {
        $definitions[$name]['aliases'][$id] = ['id' => (string) $alias, 'public' => $alias->isPublic()];
    }
}

// The HTML of a field, as FormThemeRenderingTest renders it.
$renderings = [];
foreach ([
    'default' => ['form_widget', [], false],
    'dropzone' => ['form_widget', ['layout' => 'dropzone', 'show_preview' => true], false],
    'manual' => ['form_widget', ['auto_upload' => false, 'multiple' => true, 'max_files' => 3], false],
    'constraints' => ['form_row', ['label' => 'File', 'help' => 'Help.', 'allowed_types' => ['image/png', 'application/pdf'], 'max_size' => '2M'], false],
    'invalid' => ['form_row', ['label' => 'File'], true],
    'disabled' => ['form_widget', ['disabled' => true, 'required' => false], false],
] as $name => [$function, $options, $invalid]) {
    $kernel = new RenderingKernel('test', true);
    $kernel->boot();
    $form = $kernel->getContainer()->get('test.form.factory')->create(UploadType::class, null, $options);
    if ($invalid) {
        $form->submit('{invalid');
    }
    $html = $kernel->getContainer()->get('test.twig')
        ->createTemplate('{{ '.$function.'(upload_field) }}')
        ->render(['upload_field' => $form->createView()]);
    $renderings[$name] = [
        'function' => $function,
        'options' => $options,
        'invalid' => $invalid,
        'html' => preg_replace(
            ['/(csrf-token-value=")[^"]*/', '/(policy-token-value=")[^"]*/'],
            ['$1CSRF', '$1POLICY'],
            $html,
        ),
    ];
    $kernel->shutdown();
}
$kernel = new RenderingKernel('test', true);
$kernel->boot();
foreach (['upload_application_theme.html.twig', 'upload_minimal_theme.html.twig', 'bootstrap_5_layout.html.twig', 'tailwind_2_layout.html.twig'] as $theme) {
    $kernel->getContainer()->get('test.twig')->load($theme);
}

$translations = [];
foreach (glob($package.'/translations/*.xlf') as $file) {
    $locale = explode('.', basename($file))[1];
    $translations[$locale] = (new XliffFileLoader())->load($file, $locale, 'UXUploadBundle')->all('UXUploadBundle');
}

$vendorTranslations = [];
foreach (['form', 'validator', 'security-core'] as $component) {
    foreach (glob('/work/upstream/upload-kernel-vendor/vendor/symfony/'.$component.'/Resources/translations/*.xlf') as $file) {
        $vendorTranslations[$root($file)] = str_ends_with($file, '.en.xlf') ? file_get_contents($file) : '';
    }
}

$extension = (new UXUploadBundle())->getContainerExtension();
$tree = (new XmlReferenceDumper())->dump($extension->getConfiguration([], new ContainerBuilder()));

echo $root(json_encode([
    'versions' => $versions,
    'dev' => $dev,
    // without the classes of the compiled containers and templates, whose
    // names change
    'classes' => array_values(array_filter(
        declared_classes($root),
        static fn (array $class): bool => 1 !== preg_match('/^(Container\w{7}\\\\|__TwigTemplate_|Symfony_UX_Upload_Tests_|ExtensionKernel)/', $class['name']),
    )),
    'definitions' => $definitions,
    'tree' => $tree,
    'renderings' => $renderings,
    'translations' => $translations,
    'vendor_translations' => $vendorTranslations,
    'extensions' => get_loaded_extensions(),
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR)), "\n";
