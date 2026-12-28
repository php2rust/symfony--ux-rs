<?php
// The reduced Kernel of live_component_kernel.php, required once the
// autoloader is set: a class that extends one from the vendor directory
// cannot be declared before.

namespace Symfony\UX\LiveComponent\Tests\Fixtures {
    use Composer\InstalledVersions;
    use Doctrine\Bundle\DoctrineBundle\DoctrineBundle;
    use Psr\Log\NullLogger;
    use Symfony\Bundle\FrameworkBundle\FrameworkBundle;
    use Symfony\Bundle\FrameworkBundle\Kernel\MicroKernelTrait;
    use Symfony\Bundle\SecurityBundle\SecurityBundle;
    use Symfony\Bundle\TwigBundle\TwigBundle;
    use Symfony\Component\DependencyInjection\Compiler\CompilerPassInterface;
    use Symfony\Component\DependencyInjection\Compiler\PassConfig;
    use Symfony\Component\DependencyInjection\ContainerBuilder;
    use Symfony\Component\DependencyInjection\Loader\Configurator\ContainerConfigurator;
    use Symfony\Component\HttpFoundation\Request;
    use Symfony\Component\HttpFoundation\Response;
    use Symfony\Component\HttpKernel\Kernel as BaseKernel;
    use Symfony\Component\Security\Core\User\InMemoryUser;
    use Symfony\Component\Routing\Loader\Configurator\RoutingConfigurator;
    use Symfony\UX\LiveComponent\LiveComponentBundle;
    use Symfony\UX\LiveComponent\Tests\Fixtures\Component\Component1;
    use Symfony\UX\LiveComponent\Tests\Fixtures\Entity\AliasedEntity;
    use Symfony\UX\LiveComponent\Tests\Fixtures\Entity\AliasedEntityInterface;
    use Symfony\UX\LiveComponent\Tests\Fixtures\Serializer\Entity2Normalizer;
    use Symfony\UX\LiveComponent\Tests\Fixtures\Serializer\MoneyNormalizer;
    use Symfony\UX\StimulusBundle\StimulusBundle;
    use Symfony\UX\TwigComponent\TwigComponentBundle;
    use Twig\Environment;
    use Twig\Loader\FilesystemLoader;
    use Zenstruck\Foundry\ZenstruckFoundryBundle;

    use function Symfony\Component\DependencyInjection\Loader\Configurator\service;

    /**
     * Upstream's Kernel, with its project directory in /tmp.
     */
    final class Kernel extends BaseKernel
    {
        use MicroKernelTrait;

        /** The fixture components left out: none, since the kernel has Doctrine and Foundry. */
        public const EXCLUDED = [];

        public function index(): Response
        {
            return new Response('index');
        }

        public function submitCsrfForm(Request $request): Response
        {
            // a real application has a session started: the stateless CSRF strategy is stored in it
            $request->getSession()->set('started', true);

            $form = $this->container->get('test.service_container')->get('form.factory')->create();
            $form->handleRequest($request);

            return new Response('', $form->isSubmitted() && $form->isValid() ? 200 : 422);
        }

        public function renderTemplate(string $template, ?Environment $twig = null): Response
        {
            $twig ??= $this->container->get('twig');

            return new Response($twig->render("{$template}.html.twig"));
        }

        public function renderNamespacedTemplate(string $template, ?Environment $twig = null): Response
        {
            $twig ??= $this->container->get('twig');

            return new Response($twig->render('@'.FilesystemLoader::MAIN_NAMESPACE.'/'.$template.'.html.twig'));
        }

        public function getProjectDir(): string
        {
            return '/tmp/ux-live-component';
        }

        public function registerBundles(): iterable
        {
            yield new FrameworkBundle();
            yield new TwigBundle();
            yield new DoctrineBundle();
            yield new SecurityBundle();
            yield new TwigComponentBundle();
            yield new LiveComponentBundle();
            yield new StimulusBundle();
            yield new ZenstruckFoundryBundle();
        }

        protected function build(ContainerBuilder $container): void
        {
            // workaround https://github.com/symfony/symfony/issues/50322
            $container->addCompilerPass(new class implements CompilerPassInterface {
                public function process(ContainerBuilder $container): void
                {
                    $container->removeDefinition('doctrine.orm.listeners.pdo_session_handler_schema_listener');
                }
            }, PassConfig::TYPE_BEFORE_OPTIMIZATION, 1);
        }

        protected function configureContainer(ContainerConfigurator $c): void
        {
            $c->extension('framework', [
                'csrf_protection' => ['enabled' => false],
                'secret' => 'S3CRET',
                'test' => true,
                'router' => ['utf8' => true],
                'secrets' => false,
                'http_method_override' => false,
                'property_info' => ['enabled' => true, 'with_constructor_extractor' => false],
                'php_errors' => ['log' => true],
                'validation' => [
                    'email_validation_mode' => 'html5',
                ],
                'handle_all_throwables' => true,
                'session' => [
                    'storage_factory_id' => 'session.storage.factory.mock_file',
                    'cookie_secure' => 'auto',
                    'cookie_samesite' => 'lax',
                    'handler_id' => null,
                ],
            ]);

            if ('stateful_csrf' === $this->environment) {
                $c->extension('framework', ['csrf_protection' => ['enabled' => true]]);
            }

            if ('stateless_csrf' === $this->environment) {
                $c->extension('framework', [
                    'csrf_protection' => ['enabled' => true, 'stateless_token_ids' => ['submit']],
                    'form' => ['csrf_protection' => ['token_id' => 'submit']],
                ]);
            }

            $c->extension('twig', [
                'default_path' => '%kernel.project_dir%/tests/Fixtures/templates',
            ]);

            $c->extension('security', [
                'password_hashers' => [InMemoryUser::class => 'plaintext'],
                'providers' => ['users' => ['memory' => ['users' => ['kevin' => ['password' => 'pass', 'roles' => ['ROLE_USER']]]]]],
                'firewalls' => ['main' => [
                    'lazy' => true,
                ]],
            ]);

            $c->extension('twig_component', [
                'defaults' => [
                    'Symfony\UX\LiveComponent\Tests\Fixtures\Component\\' => 'components/',
                ],
                'anonymous_template_directory' => 'components/',
            ]);

            $foundryConfig = [];
            if (null !== $doctrineBundleVersion = InstalledVersions::getVersion('zenstruck/foundry')) {
                if (version_compare($doctrineBundleVersion, '2.5.0', '>=')) {
                    $doctrineConfig['persistence']['flush_once'] = true;
                }
            }

            $c->extension('zenstruck_foundry', $foundryConfig);

            // Upstream's __DIR__: the package's tests/Fixtures.
            $fixtures = $this->getProjectDir().'/tests/Fixtures';

            $doctrineConfig = [
                'dbal' => [
                    'url' => '%env(resolve:DATABASE_URL)%',
                ],
                'orm' => [
                    'validate_xml_mapping' => true,
                    'auto_mapping' => true,
                    'mappings' => [
                        'Default' => [
                            'is_bundle' => false,
                            'type' => 'attribute',
                            'dir' => '%kernel.project_dir%/tests/Fixtures/Entity',
                            'prefix' => 'Symfony\UX\LiveComponent\Tests\Fixtures\Entity',
                            'alias' => 'Default',
                        ],
                        'XML' => [
                            'is_bundle' => false,
                            'type' => 'xml',
                            'dir' => '%kernel.project_dir%/tests/Fixtures/config/doctrine',
                            'prefix' => 'Symfony\UX\LiveComponent\Tests\Fixtures\Dto',
                            'alias' => 'XML',
                        ],
                    ],
                    'resolve_target_entities' => [
                        AliasedEntityInterface::class => AliasedEntity::class,
                    ],
                ],
            ];

            if (null !== $doctrineBundleVersion = InstalledVersions::getVersion('doctrine/doctrine-bundle')) {
                if (version_compare($doctrineBundleVersion, '2.15.0', '>=') && version_compare($doctrineBundleVersion, '4.0.0', '<')) {
                    $doctrineConfig['orm']['enable_native_lazy_objects'] = true;
                }
            }

            $c->extension('doctrine', $doctrineConfig);

            $c->services()
                ->defaults()
                ->autowire()
                ->autoconfigure()
                // disable logging errors to the console
                ->set('logger', NullLogger::class)
                ->set(MoneyNormalizer::class)->autoconfigure()->autowire()
                ->set(Entity2Normalizer::class)->autoconfigure()->autowire()
                ->load(__NAMESPACE__.'\\Component\\', $fixtures.'/Component')
                ->set(TestingDeterministicIdTwigExtension::class)
                ->args([service('ux.live_component.deterministic_id_calculator')])
                ->set('some_service_id', Component1::class)
                    ->tag('twig.component', ['live' => true])
            ;
        }

        protected function configureRoutes(RoutingConfigurator $routes): void
        {
            $routes->import('@LiveComponentBundle/config/routes.php')
                ->prefix('/_components');

            $routes->add('template', '/render-template/{template}')->controller('kernel::renderTemplate');
            $routes->add('render_namespaced_template', '/render-namespaced-template/{template}')->controller('kernel::renderNamespacedTemplate');
            $routes->add('homepage', '/')->controller('kernel::index');
            $routes->add('submit_csrf_form', '/submit-csrf-form')->controller('kernel::submitCsrfForm')->methods(['POST']);
            $routes->add('alternate_live_route', '/alt/{_live_component}/{_live_action}')->defaults(['_live_action' => 'get']);
            $routes->add('localized_route', '/locale/{_locale}/{_live_component}/{_live_action}')->defaults(['_live_action' => 'get']);
            $routes->add('route_defaults_live_route', '/route-defaults/{_live_component}/{_live_action}')->defaults(['_live_action' => 'get', '_scope' => 'storefront']);
            $routes->add('route_with_prop', '/route_with_prop/{pathProp}')->methods(['GET'])->requirements(['pathProp' => '\w+']);
            $routes->add('post_route_with_prop', '/post_route_with_prop/{pathProp}')->methods(['POST']);
            $routes->add('route_with_alias_prop', '/route_with_alias_prop/{pathAlias}')->requirements(['pathAlias' => '\w+']);
            $routes->add('route_with_two_props', '/route_with_two_props/{pathProp}/{pathAlias}')->methods(['GET'])->requirements(['pathProp' => '\w+', 'pathAlias' => '\w+']);
            $routes->add('route_with_two_path_params_but_one_prop', '/route_with_two_path_params_but_one_prop/{pathProp}/{id}')->methods(['GET'])->requirements(['pathProp' => '\w+', 'id' => '\d+']);
        }
    }
}
