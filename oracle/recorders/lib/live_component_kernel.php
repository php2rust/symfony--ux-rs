<?php
// The reduced Kernel of live_component_kernel.php, required once the
// autoloader is set: a class that extends one from the vendor directory
// cannot be declared before.

namespace Symfony\UX\LiveComponent\Tests\Fixtures {
    use Psr\Log\NullLogger;
    use Symfony\Bundle\FrameworkBundle\FrameworkBundle;
    use Symfony\Bundle\FrameworkBundle\Kernel\MicroKernelTrait;
    use Symfony\Bundle\SecurityBundle\SecurityBundle;
    use Symfony\Bundle\TwigBundle\TwigBundle;
    use Symfony\Component\DependencyInjection\Loader\Configurator\ContainerConfigurator;
    use Symfony\Component\HttpFoundation\Response;
    use Symfony\Component\HttpKernel\Kernel as BaseKernel;
    use Symfony\Component\Security\Core\User\InMemoryUser;
    use Symfony\Component\Routing\Loader\Configurator\RoutingConfigurator;
    use Symfony\UX\LiveComponent\LiveComponentBundle;
    use Symfony\UX\LiveComponent\Tests\Fixtures\Component\Component1;
    use Symfony\UX\StimulusBundle\StimulusBundle;
    use Symfony\UX\TwigComponent\TwigComponentBundle;
    use Twig\Environment;
    use Twig\Loader\FilesystemLoader;

    use function Symfony\Component\DependencyInjection\Loader\Configurator\service;

    /**
     * Upstream's Kernel without DoctrineBundle and ZenstruckFoundryBundle.
     */
    final class Kernel extends BaseKernel
    {
        use MicroKernelTrait;

        /** The fixture components left out: they need Doctrine, which the reduced kernel's install has not. */
        public const EXCLUDED = [
            'Component/FormComponentWithManyDifferentFieldsType.php',
            'Component/FormWithUserInterfaceComponent.php',
        ];

        public function index(): Response
        {
            return new Response('index');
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
            yield new SecurityBundle();
            yield new TwigComponentBundle();
            yield new LiveComponentBundle();
            yield new StimulusBundle();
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

            // Upstream's __DIR__: the package's tests/Fixtures.
            $fixtures = $this->getProjectDir().'/tests/Fixtures';

            $c->services()
                ->defaults()
                ->autowire()
                ->autoconfigure()
                // disable logging errors to the console
                ->set('logger', NullLogger::class)
                ->load(__NAMESPACE__.'\\Component\\', $fixtures.'/Component')
                ->exclude(array_map(static fn (string $file): string => $fixtures.'/'.$file, self::EXCLUDED))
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
            $routes->add('alternate_live_route', '/alt/{_live_component}/{_live_action}')->defaults(['_live_action' => 'get']);
            $routes->add('localized_route', '/locale/{_locale}/{_live_component}/{_live_action}')->defaults(['_live_action' => 'get']);
            $routes->add('route_with_prop', '/route_with_prop/{pathProp}')->methods(['GET'])->requirements(['pathProp' => '\w+']);
            $routes->add('route_with_alias_prop', '/route_with_alias_prop/{pathAlias}')->requirements(['pathAlias' => '\w+']);
            $routes->add('route_with_two_props', '/route_with_two_props/{pathProp}/{pathAlias}')->methods(['GET'])->requirements(['pathProp' => '\w+', 'pathAlias' => '\w+']);
            $routes->add('route_with_two_path_params_but_one_prop', '/route_with_two_path_params_but_one_prop/{pathProp}/{id}')->methods(['GET'])->requirements(['pathProp' => '\w+', 'id' => '\d+']);
        }
    }
}
