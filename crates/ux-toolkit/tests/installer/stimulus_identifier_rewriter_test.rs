//! Upstream: symfony/ux-toolkit tests/Installer/StimulusIdentifierRewriterTest.php

use symfony_ux_toolkit::installer::StimulusIdentifierRewriter;

use crate::support::load_fixture_kit;

const IDENTIFIERS: [(&str, &[&str]); 7] = [
    ("calendar", &["month-change", "select"]),
    ("context-menu", &["close"]),
    ("context-menu-sub", &[]),
    ("dialog", &[]),
    ("popover", &[]),
    ("tabs", &[]),
    ("toggle", &[]),
];

fn rewriter(prefix: &str) -> StimulusIdentifierRewriter {
    let identifiers = IDENTIFIERS
        .iter()
        .map(|(identifier, events)| {
            let events = events.iter().map(|event| (*event).to_owned()).collect();
            ((*identifier).to_owned(), events)
        })
        .collect();
    StimulusIdentifierRewriter::new(identifiers, prefix)
}

#[test]
fn testPrefixesTheControllersOfTheKitInTemplates() {
    let rewriter = rewriter("ui--");

    assert_eq!(
        rewriter.rewrite(r#"<div
    data-controller="dialog live"
    data-dialog-open-value="{{ open ? 'true' : 'false' }}"
    data-tabs-active-class="is-active"
>
    <button
        data-dialog-target="trigger"
        data-action="click->dialog#open keydown.esc@window->dialog#close:prevent dialog#focus"
    >Open</button>
    <div
        data-context-menu-sub-target="content"
        data-context-menu-sub-open-value="true"
        data-context-menu-target="item"
    ></div>
    <div
        data-action="calendar:select->date-picker#onSelect context-menu:close->tabs#reset"
        data-calendar-date-param="2026-10-24"
    ></div>
    <div data-action="popover:open@window->popover#handleGroupOpen live#update"></div>
    <div data-action="calendar:select@window->dialog#open calendar:open->dialog#open"></div>
</div>
{%- set dialog_trigger_attrs = {
    'data-action': 'click->dialog#open'|html_attr_type('sst'),
    'data-dialog-target': 'trigger',
} -%}
<div {{ attributes.defaults({'data-controller': 'tabs', 'data-action': 'click->tabs#open'}) }}></div>
<div
    {{ stimulus_controller('dialog') }}
    {{ stimulus_target('dialog', 'content') }}
    {{ stimulus_action('tabs', 'open') }}
></div>"#),
        r#"<div
    data-controller="ui--dialog live"
    data-ui--dialog-open-value="{{ open ? 'true' : 'false' }}"
    data-ui--tabs-active-class="is-active"
>
    <button
        data-ui--dialog-target="trigger"
        data-action="click->ui--dialog#open keydown.esc@window->ui--dialog#close:prevent ui--dialog#focus"
    >Open</button>
    <div
        data-ui--context-menu-sub-target="content"
        data-ui--context-menu-sub-open-value="true"
        data-ui--context-menu-target="item"
    ></div>
    <div
        data-action="ui--calendar:select->date-picker#onSelect ui--context-menu:close->ui--tabs#reset"
        data-ui--calendar-date-param="2026-10-24"
    ></div>
    <div data-action="popover:open@window->ui--popover#handleGroupOpen live#update"></div>
    <div data-action="ui--calendar:select@window->ui--dialog#open calendar:open->ui--dialog#open"></div>
</div>
{%- set dialog_trigger_attrs = {
    'data-action': 'click->ui--dialog#open'|html_attr_type('sst'),
    'data-ui--dialog-target': 'trigger',
} -%}
<div {{ attributes.defaults({'data-controller': 'ui--tabs', 'data-action': 'click->ui--tabs#open'}) }}></div>
<div
    {{ stimulus_controller('ui--dialog') }}
    {{ stimulus_target('ui--dialog', 'content') }}
    {{ stimulus_action('ui--tabs', 'open') }}
></div>"#
    );
}

#[test]
fn testPrefixesTheControllersOfTheKitInControllers() {
    let rewriter = rewriter("ui--");

    assert_eq!(
        rewriter.rewrite(
            r#"const toggles = this.element.querySelectorAll('[data-controller~="toggle"]');
const calendar = this.application.getControllerForElementAndIdentifier(element, 'calendar');
const trigger = item.querySelector('[data-tabs-target="trigger"]');
this.element.setAttribute('data-controller', 'dialog');
trigger.setAttribute('data-action', 'click->dialog#open');"#
        ),
        r#"const toggles = this.element.querySelectorAll('[data-controller~="ui--toggle"]');
const calendar = this.application.getControllerForElementAndIdentifier(element, 'ui--calendar');
const trigger = item.querySelector('[data-ui--tabs-target="trigger"]');
this.element.setAttribute('data-controller', 'ui--dialog');
trigger.setAttribute('data-action', 'click->ui--dialog#open');"#
    );
}

#[test]
fn testPrefixesOverlappingIdentifiersInMultiLineValues() {
    let rewriter = rewriter("ui--");

    assert_eq!(
        rewriter.rewrite(
            r#"<div
    data-controller="context-menu context-menu-sub"
    data-action="
        contextmenu->context-menu#open
        keydown.enter@document->context-menu-sub#select:prevent:stop
    "
>
    <button data-action="{{ disabled ? '' : 'click->dialog#open' }}"></button>
</div>
const menu = this.element.closest('[data-controller="context-menu"]');"#
        ),
        r#"<div
    data-controller="ui--context-menu ui--context-menu-sub"
    data-action="
        contextmenu->ui--context-menu#open
        keydown.enter@document->ui--context-menu-sub#select:prevent:stop
    "
>
    <button data-action="{{ disabled ? '' : 'click->ui--dialog#open' }}"></button>
</div>
const menu = this.element.closest('[data-controller="ui--context-menu"]');"#
    );
}

#[test]
fn testPrefixesTheControllersAndActionsOfAnExpression() {
    let rewriter = rewriter("ui--");

    assert_eq!(
        rewriter.rewrite(r#"{{ attributes.defaults({
    'data-controller': interactive ? 'popover' : false,
    'data-action': [
        'popover:open@window->popover#handleGroupOpen',
        "keydown.esc@window->popover#handleEscape",
        'calendar:select->dialog#close live#update',
    ]|join(' ')|html_attr_type('sst'),
}) }}
<button {{ attributes.defaults({'data-action': ('click->dialog#' ~ (open ? 'close' : 'open'))|html_attr_type('sst'), 'data-dialog-target': 'trigger'}) }}></button>
<div {{ attributes.defaults({
    'data-controller': [interactive ? 'tabs', 'live']|join(' '),
    'data-action': interactive ? (as == 'form' ? 'submit->tabs#open' : 'click->tabs#open') : false,
    'data-state': 'closed',
}) }}></div>"#),
        r#"{{ attributes.defaults({
    'data-controller': interactive ? 'ui--popover' : false,
    'data-action': [
        'popover:open@window->ui--popover#handleGroupOpen',
        "keydown.esc@window->ui--popover#handleEscape",
        'ui--calendar:select->ui--dialog#close live#update',
    ]|join(' ')|html_attr_type('sst'),
}) }}
<button {{ attributes.defaults({'data-action': ('click->ui--dialog#' ~ (open ? 'close' : 'open'))|html_attr_type('sst'), 'data-ui--dialog-target': 'trigger'}) }}></button>
<div {{ attributes.defaults({
    'data-controller': [interactive ? 'ui--tabs', 'live']|join(' '),
    'data-action': interactive ? (as == 'form' ? 'submit->ui--tabs#open' : 'click->ui--tabs#open') : false,
    'data-state': 'closed',
}) }}></div>"#
    );
}

#[test]
fn testPrefixesTheControllersTheKitInstallsThroughThePlaceholderAndTheEventsTheyDispatch() {
    let kit = load_fixture_kit("with-installation-placeholders");
    let contents = r#"<div data-controller="dialog notice" data-notice-target="message"></div>
<div data-action="dialog:open->app#log dialog:close->app#log dialog:notified->app#log notice:show->app#log"></div>"#;

    assert_eq!(
        StimulusIdentifierRewriter::for_kit(&kit, "ui--")
            .unwrap()
            .rewrite(contents),
        r#"<div data-controller="ui--dialog notice" data-notice-target="message"></div>
<div data-action="ui--dialog:open->app#log ui--dialog:close->app#log dialog:notified->app#log notice:show->app#log"></div>"#
    );
    assert_eq!(
        StimulusIdentifierRewriter::for_kit(&kit, "")
            .unwrap()
            .rewrite(contents),
        contents
    );
}

#[test]
fn testLeavesEverythingElseUntouched() {
    let contents = r#"<dialog
    data-slot="dialog-content"
    data-state="open"
    data-dialog="modal"
    class="group-data-[state=open]/popover:block group/tabs-list"
>
    <div data-tabs-list="true" data-calendar-day="1"></div>
    <div data-action="calendar:open->dialog-like#show"></div>
</dialog>
window.dispatchEvent(new CustomEvent('popover:open', { detail: { id } }));
cookieName: { type: String, default: 'sidebar:state' },
if (event.type === 'toggle') {}"#;

    assert_eq!(rewriter("ui--").rewrite(contents), contents);
}

#[test]
fn testDoesNothingWithoutPrefix() {
    let contents = r#"<div data-controller="dialog" data-dialog-target="content"></div>"#;

    assert_eq!(rewriter("").rewrite(contents), contents);
}
