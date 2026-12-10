<?php
// symfony/ux-live-component's LiveComponentSubscriber: onKernelRequest()
// and onKernelResponse() on hand-made events (scripts/record.sh
// live-component-subscriber).
//
// The container gives a ComponentFactory stub that knows three
// components: "live_one" (live, service "app.live_one"), "live_two"
// (live, default_action "render()") and "twig_only" (not live); any other
// name throws the factory's \InvalidArgumentException. Each case records
// the request attributes the subscriber set, or its exception (class,
// message, status code, headers, previous class), or the response.
//
// Output: crates/ux-live-component/tests/data/live_component_subscriber.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/kernel-vendor/vendor/autoload.php';
spl_autoload_register(static function (string $class): void {
    $prefix = 'Symfony\\UX\\LiveComponent\\';
    if (str_starts_with($class, $prefix)) {
        require '/work/upstream/symfony/ux-live-component/src/'.str_replace('\\', '/', substr($class, \strlen($prefix))).'.php';
    }
});

use Psr\Container\ContainerInterface;
use Symfony\Component\HttpFoundation\RedirectResponse;
use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\HttpKernel\Event\RequestEvent;
use Symfony\Component\HttpKernel\Event\ResponseEvent;
use Symfony\Component\HttpKernel\Exception\HttpExceptionInterface;
use Symfony\Component\HttpKernel\HttpKernelInterface;
use Symfony\UX\LiveComponent\EventListener\LiveComponentSubscriber;
use Symfony\UX\TwigComponent\ComponentFactory;
use Symfony\UX\TwigComponent\ComponentMetadata;

$factory = new class {
    public function metadataFor(string $name): ComponentMetadata
    {
        return match ($name) {
            'live_one' => new ComponentMetadata(['key' => 'live_one', 'class' => 'App\\LiveOne', 'service_id' => 'app.live_one', 'live' => true]),
            'live_two' => new ComponentMetadata(['key' => 'live_two', 'class' => 'App\\LiveTwo', 'service_id' => 'app.live_two', 'live' => true, 'default_action' => 'render()']),
            'twig_only' => new ComponentMetadata(['key' => 'twig_only', 'class' => 'App\\TwigOnly', 'service_id' => 'app.twig_only']),
            default => throw new \InvalidArgumentException(\sprintf('Unknown component "%s".', $name)),
        };
    }
};
$container = new class($factory) implements ContainerInterface {
    public function __construct(private object $factory)
    {
    }

    public function get(string $id): mixed
    {
        return ComponentFactory::class === $id ? $this->factory : throw new \LogicException($id);
    }

    public function has(string $id): bool
    {
        return ComponentFactory::class === $id;
    }
};
$kernel = new class implements HttpKernelInterface {
    public function handle(Request $request, int $type = self::MAIN_REQUEST, bool $catch = true): Response
    {
        return new Response();
    }
};

$keys = ['_controller', '_component_name', '_component_default_action'];

$request = static function (?string $component, string $method, array $attributes = [], bool $xhr = true): Request {
    $request = Request::create('/_components/x', $method);
    if (null !== $component) {
        $request->attributes->set('_live_component', $component);
    }
    foreach ($attributes as $key => $value) {
        $request->attributes->set($key, $value);
    }
    if ($xhr) {
        $request->headers->set('Accept', 'application/vnd.live-component+html');
        $request->headers->set('X-Requested-With', 'XMLHttpRequest');
    }

    return $request;
};

$onRequest = static function (Request $request, bool $testMode = false) use ($container, $kernel, $keys): array {
    $subscriber = new LiveComponentSubscriber($container, $testMode);
    try {
        $subscriber->onKernelRequest(new RequestEvent($kernel, $request, HttpKernelInterface::MAIN_REQUEST));
    } catch (\Throwable $e) {
        return ['exception' => [
            'class' => $e::class,
            'message' => $e->getMessage(),
            'status' => $e instanceof HttpExceptionInterface ? $e->getStatusCode() : null,
            'headers' => $e instanceof HttpExceptionInterface ? $e->getHeaders() : [],
            'previous' => $e->getPrevious() ? $e->getPrevious()::class : null,
        ]];
    }
    $attributes = [];
    foreach ($keys as $key) {
        if ($request->attributes->has($key)) {
            $attributes[$key] = $request->attributes->get($key);
        }
    }

    return ['attributes' => $attributes];
};

$onResponse = static function (Request $request, Response $response, bool $testMode = false, int $type = HttpKernelInterface::MAIN_REQUEST) use ($container, $kernel): array {
    $subscriber = new LiveComponentSubscriber($container, $testMode);
    $event = new ResponseEvent($kernel, $request, $type, $response);
    $subscriber->onKernelResponse($event);
    $response = $event->getResponse();

    return ['response' => [
        'status' => $response->getStatusCode(),
        'content' => $response->getContent(),
        'location' => $response->headers->get('Location'),
        'x_live_redirect' => $response->headers->get('X-Live-Redirect'),
        'x_custom' => $response->headers->get('X-Custom'),
    ]];
};

$redirect = static function (): Response {
    return new RedirectResponse('/target', 302, ['X-Custom' => 'kept']);
};

echo json_encode([
    'request_not_live' => $onRequest($request(null, 'GET')),
    'request_no_xhr' => $onRequest($request('live_one', 'GET', [], false)),
    'request_has_controller' => $onRequest($request('live_one', 'GET', ['_controller' => 'set.before']), true),
    'request_default_action' => $onRequest($request('live_one', 'GET')),
    'request_custom_default_action' => $onRequest($request('live_two', 'GET')),
    'request_unknown_component' => $onRequest($request('nope', 'GET')),
    'request_not_a_live_component' => $onRequest($request('twig_only', 'GET')),
    'request_action_get' => $onRequest($request('live_one', 'GET', ['_live_action' => 'save'])),
    'request_action_post' => $onRequest($request('live_one', 'POST', ['_live_action' => 'save'])),
    'response_redirect' => $onResponse($request('live_one', 'POST'), $redirect()),
    'response_redirect_sub_request' => $onResponse($request('live_one', 'POST'), $redirect(), false, HttpKernelInterface::SUB_REQUEST),
    'response_redirect_test_mode_no_accept' => $onResponse($request('live_one', 'POST', [], false), $redirect(), true),
    'response_redirect_test_mode_accept' => $onResponse($request('live_one', 'POST'), $redirect(), true),
    'response_not_redirect' => $onResponse($request('live_one', 'POST'), new Response('ok')),
    'response_not_live' => $onResponse($request(null, 'POST'), $redirect()),
], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES)."\n";
