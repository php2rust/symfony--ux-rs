<?php
// symfony/ux-live-component's LiveResponder, called as an application's
// component calls it (scripts/record.sh live-responder): the events after
// each call, or its exception (class and message, without file and line).
//
// Output: crates/ux-live-component/tests/data/live_responder.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/work/upstream/kernel-vendor/vendor/autoload.php';
require_once '/work/upstream/symfony/ux-live-component/src/LiveResponder.php';

use Symfony\UX\LiveComponent\LiveResponder;

$calls = [
    'emit' => ['emit', ['saved', ['id' => 7], 'cart']],
    'emit_defaults' => ['emit', ['saved']],
    'emit_null_component' => ['emit', ['saved', [], null]],
    'emit_scalar_name' => ['emit', [12, [], 3.5]],
    'emit_case' => ['EMIT', ['saved']],
    'emit_nothing' => ['emit', []],
    'emit_null_name' => ['emit', [null]],
    'emit_array_name' => ['emit', [['saved']]],
    'emit_text_data' => ['emit', ['saved', 'id']],
    'emit_array_component' => ['emit', ['saved', [], ['cart']]],
    'emit_up' => ['emitUp', ['saved', ['id' => 7], 'cart']],
    'emit_up_defaults' => ['emitUp', ['saved']],
    'emit_self' => ['emitSelf', ['saved', ['id' => 7]]],
    'emit_self_defaults' => ['emitSelf', ['saved']],
    'emit_self_extra' => ['emitSelf', ['saved', [], 'cart']],
    'emit_self_null_data' => ['emitSelf', ['saved', null]],
    'browser' => ['dispatchBrowserEvent', ['modal:close', ['id' => 7]]],
    'browser_defaults' => ['dispatchBrowserEvent', ['modal:close']],
    'browser_nothing' => ['dispatchBrowserEvent', []],
    'browser_text_payload' => ['dispatchBrowserEvent', ['modal:close', 'id']],
];
$cases = [];
foreach ($calls as $name => [$method, $arguments]) {
    $responder = new LiveResponder();
    try {
        $returned = $responder->$method(...$arguments);
        $cases[$name] = compact('method', 'arguments', 'returned') + [
            'events' => $responder->getEventsToEmit(),
            'browser_events' => $responder->getBrowserEventsToDispatch(),
        ];
        $responder->reset();
        $cases[$name]['after_reset'] = [$responder->getEventsToEmit(), $responder->getBrowserEventsToDispatch()];
    } catch (Error $error) {
        $cases[$name] = compact('method', 'arguments') + ['error' => [
            $error::class,
            preg_replace(['/, called in \S+ on line \d+$/', '/(?<=passed) in \S+ on line \d+/'], '', $error->getMessage()),
        ]];
    }
}
echo json_encode($cases, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_PRESERVE_ZERO_FRACTION | \JSON_THROW_ON_ERROR), "\n";
