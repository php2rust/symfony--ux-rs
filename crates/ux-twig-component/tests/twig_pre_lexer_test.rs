//! tests/Unit/TwigPreLexerTest.php: names and assertions are PHPUnit's;
//! the data providers' cases are `#[case]`s, named after their keys
//! (`:`, `@`, `-` and `.` in a key are spelled out).
//!
//! Upstream: symfony/ux-twig-component tests/Unit/TwigPreLexerTest.php

use rstest::rstest;
use symfony_ux_twig_component::twig::twig_pre_lexer::TwigPreLexer;
use twig::ErrorKind;

/// `getLexTests()`.
#[rstest]
#[case::simple_component(b"<twig:foo />", b"{{ component('foo') }}")]
#[case::component_with_attributes(
    b"<twig:foo bar=\"baz\" with_quotes=\"It's with quotes\" />",
    b"{{ component('foo', { bar: 'baz', with_quotes: 'It\\'s with quotes' }) }}"
)]
#[case::component_with_dynamic_attributes(
    b"<twig:foo dynamic=\"{{ dynamicVar }}\" :otherDynamic=\"anotherVar\" />",
    b"{{ component('foo', { dynamic: (dynamicVar), otherDynamic: anotherVar }) }}"
)]
#[case::component_with_dynamic_attribute_shorthand(
    b"<twig:foo :message />",
    b"{{ component('foo', { message: message }) }}"
)]
#[case::component_with_dynamic_attribute_shorthand_and_other_attributes(b"<twig:foo :message :type=\"kind\" bar :user_name></twig:foo>", b"{% component 'foo' with { message: message, type: kind, bar: true, user_name: user_name } %}{% endcomponent %}")]
#[case::component_with_closing_tag(
    b"<twig:foo></twig:foo>",
    b"{% component 'foo' %}{% endcomponent %}"
)]
#[case::component_with_block(
    b"<twig:foo><twig:block name=\"foo_block\">Foo</twig:block></twig:foo>",
    b"{% component 'foo' %}{% block foo_block %}Foo{% endblock %}{% endcomponent %}"
)]
#[case::component_with_traditional_block(
    b"<twig:foo>{% block foo_block %}Foo{% endblock %}</twig:foo>",
    b"{% component 'foo' %}{% block foo_block %}Foo{% endblock %}{% endcomponent %}"
)]
#[case::traditional_blocks_around_component_do_not_confuse(b"Hello {% block foo_block %}Foo{% endblock %}<twig:foo />{% block bar_block %}Bar{% endblock %}", b"Hello {% block foo_block %}Foo{% endblock %}{{ component('foo') }}{% block bar_block %}Bar{% endblock %}")]
#[case::block_in_slot(b"<twig:foo><twig:block name=\"foo_block\">{% block bg %}x{% endblock %}</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% block bg %}x{% endblock %}{% endblock %}{% endcomponent %}")]
#[case::block_in_slot_with_named_endblock(b"<twig:foo><twig:block name=\"foo_block\">{% block bg %}x{% endblock bg %}</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% block bg %}x{% endblock bg %}{% endblock %}{% endcomponent %}")]
#[case::block_in_slot_with_extra_whitespace_in_endblock(b"<twig:foo><twig:block name=\"foo_block\">{% block bg %}x{%  endblock  %}</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% block bg %}x{%  endblock  %}{% endblock %}{% endcomponent %}")]
#[case::block_in_slot_without_whitespace_in_endblock(b"<twig:foo><twig:block name=\"foo_block\">{% block bg %}x{%endblock%}</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% block bg %}x{%endblock%}{% endblock %}{% endcomponent %}")]
#[case::block_in_slot_with_whitespace_control_before_endblock(b"<twig:foo><twig:block name=\"foo_block\">{% block bg %}x{%- endblock %}</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% block bg %}x{%- endblock %}{% endblock %}{% endcomponent %}")]
#[case::block_in_slot_with_whitespace_control_after_endblock(b"<twig:foo><twig:block name=\"foo_block\">{% block bg %}x{% endblock -%}</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% block bg %}x{% endblock -%}{% endblock %}{% endcomponent %}")]
#[case::block_in_slot_with_line_control_around_endblock(b"<twig:foo><twig:block name=\"foo_block\">{% block bg %}x{%~ endblock ~%}</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% block bg %}x{%~ endblock ~%}{% endblock %}{% endcomponent %}")]
#[case::block_in_slot_with_whitespace_control_and_named_endblock(b"<twig:foo><twig:block name=\"foo_block\">{% block bg %}x{%- endblock bg -%}</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% block bg %}x{%- endblock bg -%}{% endblock %}{% endcomponent %}")]
#[case::block_in_slot_with_whitespace_control_on_block(b"<twig:foo><twig:block name=\"foo_block\">{%- block bg %}x{% endblock %}tail</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{%- block bg %}x{% endblock %}tail{% endblock %}{% endcomponent %}")]
#[case::block_in_slot_without_whitespace_in_block(b"<twig:foo><twig:block name=\"foo_block\">{%block bg%}x{% endblock %}tail</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{%block bg%}x{% endblock %}tail{% endblock %}{% endcomponent %}")]
#[case::shorthand_block_in_slot(b"<twig:foo><twig:block name=\"foo_block\">{% block bg \"x\" %}tail</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% block bg \"x\" %}tail{% endblock %}{% endcomponent %}")]
#[case::shorthand_block_in_slot_with_expression(b"<twig:foo><twig:block name=\"foo_block\">{% block bg bar|upper %}tail</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% block bg bar|upper %}tail{% endblock %}{% endcomponent %}")]
#[case::nested_blocks_in_slot_with_named_endblocks(b"<twig:foo><twig:block name=\"foo_block\">{% block a %}{% block b %}x{% endblock b %}y{% endblock a %}</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% block a %}{% block b %}x{% endblock b %}y{% endblock a %}{% endblock %}{% endcomponent %}")]
#[case::nested_slot_next_to_named_endblock(b"<twig:foo><twig:block name=\"foo_block\"><twig:bar><twig:block name=\"inner\">{% block b %}x{% endblock b %}</twig:block></twig:bar>tail</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% component 'bar' %}{% block inner %}{% block b %}x{% endblock b %}{% endblock %}{% endcomponent %}tail{% endblock %}{% endcomponent %}")]
#[case::block_in_slot_with_endblock_inside_comment(b"<twig:foo><twig:block name=\"foo_block\">{% block bg %}{# {% endblock %} #}x{% endblock %}</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% block bg %}{# {% endblock %} #}x{% endblock %}{% endblock %}{% endcomponent %}")]
#[case::component_with_commented_block(
    b"<twig:foo name=\"bar\">{#  {% block baz %}#}</twig:foo>",
    b"{% component 'foo' with { name: 'bar' } %}{#  {% block baz %}#}{% endcomponent %}"
)]
#[case::component_with_component_inside_block(b"<twig:foo><twig:block name=\"foo_block\"><twig:bar /></twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{{ component('bar') }}{% endblock %}{% endcomponent %}")]
#[case::component_with_embedded_component_inside_block(b"<twig:foo><twig:block name=\"foo_block\"><twig:bar><twig:baz /></twig:bar></twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% component 'bar' %}{% block content %}{{ component('baz') }}{% endblock %}{% endcomponent %}{% endblock %}{% endcomponent %}")]
#[case::block_prefixed_component_name(b"<twig:foo><twig:block name=\"foo_block\"><twig:blockquote>Quote</twig:blockquote></twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% component 'blockquote' %}{% block content %}Quote{% endblock %}{% endcomponent %}{% endblock %}{% endcomponent %}")]
#[case::block_prefixed_component_name_self_closing(b"<twig:foo><twig:block name=\"foo_block\"><twig:blockquote /></twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{{ component('blockquote') }}{% endblock %}{% endcomponent %}")]
#[case::block_prefixed_component_name_with_dash(b"<twig:foo><twig:block name=\"foo_block\"><twig:block-title /></twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{{ component('block-title') }}{% endblock %}{% endcomponent %}")]
#[case::block_prefixed_component_name_with_colon(b"<twig:foo><twig:block name=\"foo_block\"><twig:block:title /></twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{{ component('block:title') }}{% endblock %}{% endcomponent %}")]
#[case::block_prefixed_component_name_with_suffix(b"<twig:foo><twig:block name=\"foo_block\"><twig:blocked /></twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{{ component('blocked') }}{% endblock %}{% endcomponent %}")]
#[case::block_prefixed_component_name_in_traditional_block(b"<twig:foo>{% block foo_block %}<twig:blockquote />{% endblock %}</twig:foo>", b"{% component 'foo' %}{% block foo_block %}<twig:blockquote />{% endblock %}{% endcomponent %}")]
#[case::block_prefixed_component_name_capitalized(b"<twig:foo><twig:block name=\"foo_block\"><twig:Blockquote /></twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{{ component('Blockquote') }}{% endblock %}{% endcomponent %}")]
#[case::block_prefixed_component_name_outside_block(b"<twig:foo><twig:blockquote /></twig:foo>", b"{% component 'foo' %}{% block content %}{{ component('blockquote') }}{% endblock %}{% endcomponent %}")]
#[case::block_prefixed_component_name_around_a_real_nested_block(b"<twig:foo><twig:block name=\"a\"><twig:blockquote /><twig:bar><twig:block name=\"b\">x</twig:block></twig:bar></twig:block></twig:foo>", b"{% component 'foo' %}{% block a %}{{ component('blockquote') }}{% component 'bar' %}{% block b %}x{% endblock %}{% endcomponent %}{% endblock %}{% endcomponent %}")]
#[case::traditional_block_with_whitespace_control(
    b"<twig:foo>{%- block b %}x{% endblock %}</twig:foo>",
    b"{% component 'foo' %}{%- block b %}x{% endblock %}{% endcomponent %}"
)]
#[case::traditional_block_with_line_control(
    b"<twig:foo>{%~ block b %}x{% endblock %}</twig:foo>",
    b"{% component 'foo' %}{%~ block b %}x{% endblock %}{% endcomponent %}"
)]
#[case::traditional_block_without_whitespace(
    b"<twig:foo>{%block b%}x{% endblock %}</twig:foo>",
    b"{% component 'foo' %}{%block b%}x{% endblock %}{% endcomponent %}"
)]
#[case::traditional_block_with_extra_whitespace(
    b"<twig:foo>{%  block  b %}x{% endblock %}</twig:foo>",
    b"{% component 'foo' %}{%  block  b %}x{% endblock %}{% endcomponent %}"
)]
#[case::traditional_block_with_whitespace_control_after_name(
    b"<twig:foo>{% block b -%}x{% endblock %}</twig:foo>",
    b"{% component 'foo' %}{% block b -%}x{% endblock %}{% endcomponent %}"
)]
#[case::traditional_block_with_line_control_after_name(
    b"<twig:foo>{% block b ~%}x{% endblock %}</twig:foo>",
    b"{% component 'foo' %}{% block b ~%}x{% endblock %}{% endcomponent %}"
)]
#[case::traditional_block_with_whitespace_control_on_both_sides(
    b"<twig:foo>{%- block b -%}x{%- endblock -%}</twig:foo>",
    b"{% component 'foo' %}{%- block b -%}x{%- endblock -%}{% endcomponent %}"
)]
#[case::traditional_shorthand_block_with_whitespace_control(
    b"<twig:foo>{%- block b \"x\" %}</twig:foo>",
    b"{% component 'foo' %}{%- block b \"x\" %}{% endcomponent %}"
)]
#[case::block_prefixed_tag_name(
    b"<twig:foo>a{% blockish %}</twig:foo>",
    b"{% component 'foo' %}{% block content %}a{% blockish %}{% endblock %}{% endcomponent %}"
)]
#[case::component_with_embedded_component(b"<twig:foo>foo_content<twig:bar><twig:baz /></twig:bar></twig:foo>", b"{% component 'foo' %}{% block content %}foo_content{% component 'bar' %}{% block content %}{{ component('baz') }}{% endblock %}{% endcomponent %}{% endblock %}{% endcomponent %}")]
#[case::attribute_with_no_value(b"<twig:foo bar />", b"{{ component('foo', { bar: true }) }}")]
#[case::attribute_with_no_value_and_no_attributes(b"<twig:foo/>", b"{{ component('foo') }}")]
#[case::component_with_default_block_content(
    b"<twig:foo>Foo</twig:foo>",
    b"{% component 'foo' %}{% block content %}Foo{% endblock %}{% endcomponent %}"
)]
#[case::component_with_default_block_that_holds_a_component_and_multi_blocks(b"<twig:foo>Foo <twig:bar /><twig:block name=\"other_block\">Other block</twig:block></twig:foo>", b"{% component 'foo' %}{% block content %}Foo {{ component('bar') }}{% endblock %}{% block other_block %}Other block{% endblock %}{% endcomponent %}")]
#[case::component_with_character__colon__on_his_name(
    b"<twig:foo:bar></twig:foo:bar>",
    b"{% component 'foo:bar' %}{% endcomponent %}"
)]
#[case::component_with_character__at__on_his_name(
    b"<twig:@foo></twig:@foo>",
    b"{% component '@foo' %}{% endcomponent %}"
)]
#[case::component_with_character___on_his_name(
    b"<twig:foo-bar></twig:foo-bar>",
    b"{% component 'foo-bar' %}{% endcomponent %}"
)]
#[case::component_with_character___on_his_name_2(
    b"<twig:foo.bar></twig:foo.bar>",
    b"{% component 'foo.bar' %}{% endcomponent %}"
)]
#[case::nested_component_2_levels(b"<twig:foo><twig:block name=\"child\"><twig:bar><twig:block name=\"message\">Hello World!</twig:block></twig:bar></twig:block></twig:foo>", b"{% component 'foo' %}{% block child %}{% component 'bar' %}{% block message %}Hello World!{% endblock %}{% endcomponent %}{% endblock %}{% endcomponent %}")]
#[case::component_with_mixture_of_string_and_twig_in_argument(
    b"<twig:foo text=\"Hello {{ name }}!\"/>",
    b"{{ component('foo', { text: 'Hello '~(name)~'!' }) }}"
)]
#[case::component_with_mixture_of_dynamic_twig_from_start(
    b"<twig:foo text=\"{{ name   }} is my name{{ ending~'!!' }}\"/>",
    b"{{ component('foo', { text: (name)~' is my name'~(ending~'!!') }) }}"
)]
#[case::dynamic_attribute_with_quotation_included(
    b"<twig:foo text=\"{{ \"hello!\" }}\"/>",
    b"{{ component('foo', { text: (\"hello!\") }) }}"
)]
#[case::component_with_mixture_of_string_and_twig_with_quote_in_argument(
    b"<twig:foo text=\"Hello {{ name }}, I'm Theo!\"/>",
    b"{{ component('foo', { text: 'Hello '~(name)~', I\\'m Theo!' }) }}"
)]
#[case::component_with_trailing_backslash_in_attribute(
    b"<twig:Foo title=\"a\\\" b=\"2\" />",
    b"{{ component('Foo', { title: 'a\\\\', b: '2' }) }}"
)]
#[case::component_with_escaped_quote_in_attribute(
    b"<twig:Foo title=\"a\\'b\" />",
    b"{{ component('Foo', { title: 'a\\'b' }) }}"
)]
#[case::component_with_escaped_backslash_in_attribute(
    b"<twig:Foo title=\"App\\\\Entity\" b=\"a\\\\\" />",
    b"{{ component('Foo', { title: 'App\\\\Entity', b: 'a\\\\' }) }}"
)]
#[case::component_with_escape_sequence_in_attribute(
    b"<twig:Foo title=\"a\\nb\" />",
    b"{{ component('Foo', { title: 'a\\nb' }) }}"
)]
#[case::component_with_backslash_before_twig_expression_in_attribute(
    b"<twig:Foo title=\"a\\{{ name }}b\\\" />",
    b"{{ component('Foo', { title: 'a\\\\'~(name)~'b\\\\' }) }}"
)]
#[case::component_with_nested_hash_in_argument(
    b"<twig:foo class=\"{{ css({lg: {p: '4'}}) }}\"/>",
    b"{{ component('foo', { class: (css({lg: {p: '4'}})) }) }}"
)]
#[case::component_with_double_close_inside_string_in_argument(
    b"<twig:foo text=\"{{ '}}' }}\"/>",
    b"{{ component('foo', { text: ('}}') }) }}"
)]
#[case::component_where_entire_default_block_is_embedded_component(b"<twig:foo>\n    <twig:bar>bar content</twig:bar>\n</twig:foo>", b"{% component 'foo' %}\n    {% block content %}{% component 'bar' %}{% block content %}bar content{% endblock %}{% endcomponent %}\n{% endblock %}{% endcomponent %}")]
#[case::component_where_entire_default_block_is_embedded_component_self_closing(b"<twig:foo>\n    <twig:bar />\n</twig:foo>", b"{% component 'foo' %}\n    {% block content %}{{ component('bar') }}\n{% endblock %}{% endcomponent %}")]
#[case::component_where_entire_default_block_is_twig_embed(b"<twig:Alert>\n    <p>\n        {% embed \"my_embed.html.twig\" with { foo: 'bar' } %}{% endembed %}\n    </p>\n</twig:Alert>", b"{% component 'Alert' %}\n    {% block content %}<p>\n        {% embed \"my_embed.html.twig\" with { foo: 'bar' } %}{% endembed %}\n    </p>\n{% endblock %}{% endcomponent %}")]
#[case::component_where_entire_default_block_is_twig_embed_with_block_string(b"<twig:Alert>\n    <p>\n        {% embed \"my_embed.html.twig\" %}\n            {% block my_embed_block \"foo\" %}\n        {% endembed %}\n    </p>\n</twig:Alert>", b"{% component 'Alert' %}\n    {% block content %}<p>\n        {% embed \"my_embed.html.twig\" %}\n            {% block my_embed_block \"foo\" %}\n        {% endembed %}\n    </p>\n{% endblock %}{% endcomponent %}")]
#[case::component_where_entire_default_block_is_twig_embed_with_block_variable(b"<twig:Alert>\n    <p>\n        {% embed \"my_embed.html.twig\" %}\n            {% block my_embed_block fooVar %}\n        {% endembed %}\n    </p>\n</twig:Alert>", b"{% component 'Alert' %}\n    {% block content %}<p>\n        {% embed \"my_embed.html.twig\" %}\n            {% block my_embed_block fooVar %}\n        {% endembed %}\n    </p>\n{% endblock %}{% endcomponent %}")]
#[case::component_where_entire_default_block_is_twig_embed_with_block_expanded(b"<twig:Alert>\n    <p>\n        {% embed \"my_embed.html.twig\" %}\n            {% block my_embed_block %}bar{% endblock %}\n        {% endembed %}\n    </p>\n</twig:Alert>", b"{% component 'Alert' %}\n    {% block content %}<p>\n        {% embed \"my_embed.html.twig\" %}\n            {% block my_embed_block %}bar{% endblock %}\n        {% endembed %}\n    </p>\n{% endblock %}{% endcomponent %}")]
#[case::component_where_entire_default_block_is_twig_embed_with_block_variable_and_manipulations(b"<twig:Alert>\n    <p>\n        {% embed \"my_embed.html.twig\" %}\n            {% block my_embed_block doSomething(fooVar)|u.camel.title.truncate(5) %}\n        {% endembed %}\n    </p>\n</twig:Alert>", b"{% component 'Alert' %}\n    {% block content %}<p>\n        {% embed \"my_embed.html.twig\" %}\n            {% block my_embed_block doSomething(fooVar)|u.camel.title.truncate(5) %}\n        {% endembed %}\n    </p>\n{% endblock %}{% endcomponent %}")]
#[case::twig_embed_with_whitespace_control(b"<twig:foo>a{%- embed \"e.twig\" %}{% block b %}y{% endblock %}{% endembed %}</twig:foo>", b"{% component 'foo' %}{% block content %}a{%- embed \"e.twig\" %}{% block b %}y{% endblock %}{% endembed %}{% endblock %}{% endcomponent %}")]
#[case::twig_embed_without_whitespace(b"<twig:foo>a{%embed \"e.twig\" %}{% block b %}y{% endblock %}{% endembed %}</twig:foo>", b"{% component 'foo' %}{% block content %}a{%embed \"e.twig\" %}{% block b %}y{% endblock %}{% endembed %}{% endblock %}{% endcomponent %}")]
#[case::twig_embed_with_closing_delimiter_in_string(b"<twig:foo>a{% embed \"e.twig\" with { x: \"%}<twig:bar />\" } %}{% block b %}y{% endblock %}{% endembed %}{% block c %}z{% endblock %}</twig:foo>", b"{% component 'foo' %}{% block content %}a{% embed \"e.twig\" with { x: \"%}<twig:bar />\" } %}{% block b %}y{% endblock %}{% endembed %}{% endblock %}{% block c %}z{% endblock %}{% endcomponent %}")]
#[case::twig_embed_as_first_component_content(b"<twig:foo>{% embed \"e.twig\" %}{% endembed %}</twig:foo>", b"{% component 'foo' %}{% block content %}{% embed \"e.twig\" %}{% endembed %}{% endblock %}{% endcomponent %}")]
#[case::twig_embed_as_first_component_content_with_whitespace_control(b"<twig:foo>{%- embed \"e.twig\" %}{% endembed %}</twig:foo>", b"{% component 'foo' %}{% block content %}{%- embed \"e.twig\" %}{% endembed %}{% endblock %}{% endcomponent %}")]
#[case::twig_embed_as_first_component_content_without_whitespace(b"<twig:foo>{%embed \"e.twig\" %}{% endembed %}</twig:foo>", b"{% component 'foo' %}{% block content %}{%embed \"e.twig\" %}{% endembed %}{% endblock %}{% endcomponent %}")]
#[case::twig_embed_as_first_component_content_with_block(b"<twig:foo>{% embed \"e.twig\" %}{% block b %}y{% endblock %}{% endembed %}</twig:foo>", b"{% component 'foo' %}{% block content %}{% embed \"e.twig\" %}{% block b %}y{% endblock %}{% endembed %}{% endblock %}{% endcomponent %}")]
#[case::twig_embed_as_first_component_content_after_newline(b"<twig:foo>\n{% embed \"e.twig\" %}{% endembed %}\n</twig:foo>", b"{% component 'foo' %}\n{% block content %}{% embed \"e.twig\" %}{% endembed %}\n{% endblock %}{% endcomponent %}")]
#[case::twig_embed_as_first_slot_content(b"<twig:foo><twig:block name=\"b\">{% embed \"e.twig\" %}{% endembed %}</twig:block></twig:foo>", b"{% component 'foo' %}{% block b %}{% embed \"e.twig\" %}{% endembed %}{% endblock %}{% endcomponent %}")]
#[case::twig_endembed_with_whitespace_control(b"<twig:foo>a{% embed \"e.twig\" %}{% block b %}y{% endblock %}{% endembed -%}{% block c %}z{% endblock %}</twig:foo>", b"{% component 'foo' %}{% block content %}a{% embed \"e.twig\" %}{% block b %}y{% endblock %}{% endembed -%}{% endblock %}{% block c %}z{% endblock %}{% endcomponent %}")]
#[case::twig_endembed_with_whitespace_control_before(b"<twig:foo>a{% embed \"e.twig\" %}{% block b %}y{% endblock %}{%- endembed %}{% block c %}z{% endblock %}</twig:foo>", b"{% component 'foo' %}{% block content %}a{% embed \"e.twig\" %}{% block b %}y{% endblock %}{%- endembed %}{% endblock %}{% block c %}z{% endblock %}{% endcomponent %}")]
#[case::twig_endembed_without_whitespace(b"<twig:foo>a{% embed \"e.twig\" %}{% block b %}y{% endblock %}{%endembed%}{% block c %}z{% endblock %}</twig:foo>", b"{% component 'foo' %}{% block content %}a{% embed \"e.twig\" %}{% block b %}y{% endblock %}{%endembed%}{% endblock %}{% block c %}z{% endblock %}{% endcomponent %}")]
#[case::twig_embed_nested_in_embed(b"<twig:foo>a{% embed \"o.twig\" %}{% embed \"i.twig\" %}{% endembed %}{% block b %}y{% endblock %}{% endembed %}</twig:foo>", b"{% component 'foo' %}{% block content %}a{% embed \"o.twig\" %}{% embed \"i.twig\" %}{% endembed %}{% block b %}y{% endblock %}{% endembed %}{% endblock %}{% endcomponent %}")]
#[case::component_inside_twig_embed_closes_its_default_block_before_a_block(b"<twig:foo>{% embed \"e.twig\" %}<twig:bar>x{% block b %}y{% endblock %}</twig:bar>{% endembed %}</twig:foo>", b"{% component 'foo' %}{% block content %}{% embed \"e.twig\" %}{% component 'bar' %}{% block content %}x{% endblock %}{% block b %}y{% endblock %}{% endcomponent %}{% endembed %}{% endblock %}{% endcomponent %}")]
#[case::closing_tag_after_unclosed_twig_embed(b"<twig:foo>{% embed \"e.twig\" %}</twig:foo>", b"{% component 'foo' %}{% block content %}{% embed \"e.twig\" %}{% endblock %}{% endcomponent %}")]
#[case::string_inside_of_twig_code_not_escaped(b"<twig:TabbedCodeBlocks :files=\"[\n    'src/Twig/MealPlanner.php',\n    'templates/components/MealPlanner.html.twig',\n]\" />", b"{{ component('TabbedCodeBlocks', { files: [\n    'src/Twig/MealPlanner.php',\n    'templates/components/MealPlanner.html.twig',\n] }) }}")]
#[case::component_with_dashed_attribute(
    b"<twig:foobar data-action=\"foo#bar\"></twig:foobar>",
    b"{% component 'foobar' with { 'data-action': 'foo#bar' } %}{% endcomponent %}"
)]
#[case::component_with_dashed_attribute_self_closing(
    b"<twig:foobar data-action=\"foo#bar\" />",
    b"{{ component('foobar', { 'data-action': 'foo#bar' }) }}"
)]
#[case::component_with_colon_attribute(
    b"<twig:foobar my:attribute=\"yo\"></twig:foobar>",
    b"{% component 'foobar' with { 'my:attribute': 'yo' } %}{% endcomponent %}"
)]
#[case::component_with__at__attribute(
    b"<twig:foobar @attribute=\"yo\"></twig:foobar>",
    b"{% component 'foobar' with { '@attribute': 'yo' } %}{% endcomponent %}"
)]
#[case::component_with_nested__at__attribute(
    b"<twig:foobar foo:@attribute=\"yo\"></twig:foobar>",
    b"{% component 'foobar' with { 'foo:@attribute': 'yo' } %}{% endcomponent %}"
)]
#[case::component_with_truthy_attribute(
    b"<twig:foobar data-turbo-stream></twig:foobar>",
    b"{% component 'foobar' with { 'data-turbo-stream': true } %}{% endcomponent %}"
)]
#[case::component_with_empty_attributes(b"<twig:foobar data-turbo-stream=\"\" my-attribute=''></twig:foobar>", b"{% component 'foobar' with { 'data-turbo-stream': '', 'my-attribute': '' } %}{% endcomponent %}")]
#[case::ignore_twig_comment(
    b"{# <twig:Alert/> #} <twig:Alert/>",
    b"{# <twig:Alert/> #} {{ component('Alert') }}"
)]
#[case::file_ended_with_comments(b"{# <twig:Alert/> #}", b"{# <twig:Alert/> #}")]
#[case::mixing_component_and_file_ended_with_comments(
    b"<twig:Alert/> {# <twig:Alert/> #}",
    b"{{ component('Alert') }} {# <twig:Alert/> #}"
)]
#[case::ignore_content_of_verbatim_block(
    b"{% verbatim %}<twig:Alert/>{% endverbatim %}",
    b"{% verbatim %}<twig:Alert/>{% endverbatim %}"
)]
#[case::ignore_content_of_verbatim_block_with_whitespace_trim(
    b"{%- verbatim -%}<twig:Alert/>{%- endverbatim -%}",
    b"{%- verbatim -%}<twig:Alert/>{%- endverbatim -%}"
)]
#[case::ignore_content_of_verbatim_block_with_line_trim(
    b"{%~ verbatim ~%}<twig:Alert/>{%~ endverbatim ~%}",
    b"{%~ verbatim ~%}<twig:Alert/>{%~ endverbatim ~%}"
)]
#[case::ignore_content_of_verbatim_block_without_spaces(
    b"{%verbatim%}<twig:Alert/>{%endverbatim%}",
    b"{%verbatim%}<twig:Alert/>{%endverbatim%}"
)]
#[case::ignore_content_of_verbatim_block_with_extra_spaces(
    b"{%   verbatim   %}<twig:Alert/>{%   endverbatim   %}",
    b"{%   verbatim   %}<twig:Alert/>{%   endverbatim   %}"
)]
#[case::ignore_content_of_verbatim_block_with_newlines_in_tags(
    b"{%\nverbatim\n%}<twig:Alert/>{%\nendverbatim\n%}",
    b"{%\nverbatim\n%}<twig:Alert/>{%\nendverbatim\n%}"
)]
#[case::ignore_content_of_verbatim_block_with_mixed_delimiters(
    b"{%- verbatim %}<twig:Alert/>{% endverbatim -%}",
    b"{%- verbatim %}<twig:Alert/>{% endverbatim -%}"
)]
#[case::verbatim_block_as_the_whole_component_content(b"<twig:foo>{% verbatim %}<twig:Alert/>{% endverbatim %}</twig:foo>", b"{% component 'foo' %}{% block content %}{% verbatim %}<twig:Alert/>{% endverbatim %}{% endblock %}{% endcomponent %}")]
#[case::verbatim_block_after_text_in_a_component(b"<twig:foo>a{% verbatim %}<twig:Alert/>{% endverbatim %}</twig:foo>", b"{% component 'foo' %}{% block content %}a{% verbatim %}<twig:Alert/>{% endverbatim %}{% endblock %}{% endcomponent %}")]
#[case::verbatim_block_in_slot(b"<twig:foo><twig:block name=\"foo_block\">{% verbatim %}{% block bg %}{% endverbatim %}tail</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% verbatim %}{% block bg %}{% endverbatim %}tail{% endblock %}{% endcomponent %}")]
#[case::verbatim_endblock_in_slot(b"<twig:foo><twig:block name=\"foo_block\">{% verbatim %}{% endblock %}{% endverbatim %}tail</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% verbatim %}{% endblock %}{% endverbatim %}tail{% endblock %}{% endcomponent %}")]
#[case::verbatim_named_endblock_in_slot(b"<twig:foo><twig:block name=\"foo_block\">{% verbatim %}{% endblock bg %}{% endverbatim %}tail</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% verbatim %}{% endblock bg %}{% endverbatim %}tail{% endblock %}{% endcomponent %}")]
#[case::verbatim_closing_slot_tag_in_slot(b"<twig:foo><twig:block name=\"foo_block\">{% verbatim %}</twig:block>{% endverbatim %}tail</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% verbatim %}</twig:block>{% endverbatim %}tail{% endblock %}{% endcomponent %}")]
#[case::verbatim_block_in_traditional_block(b"<twig:foo>{% block bg %}{% verbatim %}{% block x %}{% endverbatim %}tail{% endblock %}</twig:foo>", b"{% component 'foo' %}{% block bg %}{% verbatim %}{% block x %}{% endverbatim %}tail{% endblock %}{% endcomponent %}")]
#[case::verbatim_endblock_in_traditional_block(b"<twig:foo>{% block bg %}{% verbatim %}{% endblock %}{% endverbatim %}tail{% endblock %}</twig:foo>", b"{% component 'foo' %}{% block bg %}{% verbatim %}{% endblock %}{% endverbatim %}tail{% endblock %}{% endcomponent %}")]
#[case::comment_marker_in_verbatim_in_slot(b"<twig:foo><twig:block name=\"foo_block\">{% verbatim %}{# {% endverbatim %}tail</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% verbatim %}{# {% endverbatim %}tail{% endblock %}{% endcomponent %}")]
#[case::block_after_verbatim_in_slot(b"<twig:foo><twig:block name=\"foo_block\">{% verbatim %}{% endblock %}{% endverbatim %}{% block bg %}x{% endblock bg %}tail</twig:block></twig:foo>", b"{% component 'foo' %}{% block foo_block %}{% verbatim %}{% endblock %}{% endverbatim %}{% block bg %}x{% endblock bg %}tail{% endblock %}{% endcomponent %}")]
#[case::endblock_in_output_expression_string_in_traditional_block(
    b"<twig:foo>{% block b %}{{ \"{% endblock %}\" }}x{% endblock %}</twig:foo>",
    b"{% component 'foo' %}{% block b %}{{ \"{% endblock %}\" }}x{% endblock %}{% endcomponent %}"
)]
#[case::endblock_in_tag_string_in_traditional_block(b"<twig:foo>{% block b %}{% set s = \"{% endblock %}\" %}x{% endblock %}</twig:foo>", b"{% component 'foo' %}{% block b %}{% set s = \"{% endblock %}\" %}x{% endblock %}{% endcomponent %}")]
#[case::comment_marker_in_string_in_traditional_block(b"<twig:foo>{% block b %}{{ \"{count, plural, one {# item} other {# items}}\"|trans }}{% endblock %}<twig:bar/></twig:foo>", b"{% component 'foo' %}{% block b %}{{ \"{count, plural, one {# item} other {# items}}\"|trans }}{% endblock %}{% block content %}{{ component('bar') }}{% endblock %}{% endcomponent %}")]
#[case::slot_closing_tag_in_output_expression_string(
    b"<twig:foo><twig:block name=\"s\">{{ \"</twig:block>\" }}x</twig:block></twig:foo>",
    b"{% component 'foo' %}{% block s %}{{ \"</twig:block>\" }}x{% endblock %}{% endcomponent %}"
)]
#[case::slot_closing_tag_in_tag_string(b"<twig:foo><twig:block name=\"s\">{% set s = \"</twig:block>\" %}x</twig:block></twig:foo>", b"{% component 'foo' %}{% block s %}{% set s = \"</twig:block>\" %}x{% endblock %}{% endcomponent %}")]
#[case::comment_marker_in_string_in_slot(b"<twig:foo><twig:block name=\"s\">{{ \"{#\" }}<twig:bar/></twig:block></twig:foo>", b"{% component 'foo' %}{% block s %}{{ \"{#\" }}{{ component('bar') }}{% endblock %}{% endcomponent %}")]
#[case::unclosed_comment_at_the_end(
    b"<twig:foo/>{# never closed",
    b"{{ component('foo') }}{# never closed#}"
)]
#[case::unclosed_slot_at_the_end(
    b"<twig:block name=\"a\"><twig:block name=\"b\"></twig:block>",
    b"{% block a %}{% block b %}{% endblock %}{% endblock %}"
)]
#[case::ignore_comment_like_token_inside_output_expression(b"There are {{ '{count, plural, one {# item} other {# items}}'|trans({'count': 42}) }}!\n<twig:Alert/>", b"There are {{ '{count, plural, one {# item} other {# items}}'|trans({'count': 42}) }}!\n{{ component('Alert') }}")]
#[case::ignore_double_close_inside_string_in_output_expression(
    b"{{ \"}}\" }} <twig:Alert/>",
    b"{{ \"}}\" }} {{ component('Alert') }}"
)]
#[case::ignore_comment_like_token_inside_double_quoted_string(
    b"{{ \"{# not a comment #}\" }} <twig:Alert/>",
    b"{{ \"{# not a comment #}\" }} {{ component('Alert') }}"
)]
#[case::preserve_escaped_quote_inside_output_expression(
    b"{{ 'it\\'s }}' }} <twig:Alert/>",
    b"{{ 'it\\'s }}' }} {{ component('Alert') }}"
)]
#[case::ignore_component_tag_inside_string_after_nested_hash_in_output_expression(
    b"{{ format({a: {b: 1}}, '<twig:Alert/>') }} <twig:Alert/>",
    b"{{ format({a: {b: 1}}, '<twig:Alert/>') }} {{ component('Alert') }}"
)]
#[case::ignore_closing_tag_inside_string_after_nested_hash_in_block(b"<twig:foo>{{ format({a: {b: 1}}, '</twig:foo>') }}</twig:foo>", b"{% component 'foo' %}{% block content %}{{ format({a: {b: 1}}, '</twig:foo>') }}{% endblock %}{% endcomponent %}")]
#[case::output_expression_inside_component_opens_default_block(
    b"<twig:Foo>{{ bar }}</twig:Foo>",
    b"{% component 'Foo' %}{% block content %}{{ bar }}{% endblock %}{% endcomponent %}"
)]
#[case::ignore_component_tag_inside_props_doc_comment(b"{% props\n    ## string Rendered inside <twig:Tabs:Item> as the label.\n    label = null,\n%}\n<twig:Alert/>", b"{% props\n    ## string Rendered inside <twig:Tabs:Item> as the label.\n    label = null,\n%}\n{{ component('Alert') }}")]
#[case::ignore_quote_inside_props_doc_comment(
    b"{% props\n    ## string It's the label.\n    label = null,\n%}\n<twig:Alert/>",
    b"{% props\n    ## string It's the label.\n    label = null,\n%}\n{{ component('Alert') }}"
)]
#[case::ignore_component_tag_inside_inline_comment_in_tag(
    b"{% set label = null # see <twig:Tabs:Item>\n%}<twig:Alert/>",
    b"{% set label = null # see <twig:Tabs:Item>\n%}{{ component('Alert') }}"
)]
#[case::ignore_tag_close_inside_inline_comment_in_tag(
    b"{% set label = null # not the end %} <twig:Tabs:Item>\n%}<twig:Alert/>",
    b"{% set label = null # not the end %} <twig:Tabs:Item>\n%}{{ component('Alert') }}"
)]
#[case::ignore_component_tag_inside_string_in_tag(
    b"{% set html = '<twig:Alert>' %}<twig:Alert/>",
    b"{% set html = '<twig:Alert>' %}{{ component('Alert') }}"
)]
#[case::ignore_component_tag_inside_inline_comment_in_output_expression(
    b"{{ label # see <twig:Tabs:Item>\n}}<twig:Alert/>",
    b"{{ label # see <twig:Tabs:Item>\n}}{{ component('Alert') }}"
)]
#[case::ignore_quote_inside_inline_comment_in_output_expression(
    b"{{ label # it's the label\n}}<twig:Alert/>",
    b"{{ label # it's the label\n}}{{ component('Alert') }}"
)]
#[case::tag_inside_component_opens_default_block(b"<twig:Foo>{% set bar = 1 %}{{ bar }}</twig:Foo>", b"{% component 'Foo' %}{% block content %}{% set bar = 1 %}{{ bar }}{% endblock %}{% endcomponent %}")]
#[case::named_block_after_tag_inside_component(b"<twig:Foo>{% set bar = 1 %}{% block baz %}{{ bar }}{% endblock %}</twig:Foo>", b"{% component 'Foo' %}{% block content %}{% set bar = 1 %}{% endblock %}{% block baz %}{{ bar }}{% endblock %}{% endcomponent %}")]
#[case::component_attr_spreading_self_closing(
    b"<twig:foobar bar=\"baz\"{{...attr}}/>",
    b"{{ component('foobar', { bar: 'baz', ...attr }) }}"
)]
#[case::component_attr_spreading_self_closing2(
    b"<twig:foobar bar=\"baz\"{{ ...customAttrs }} />",
    b"{{ component('foobar', { bar: 'baz', ...customAttrs }) }}"
)]
#[case::component_attr_spreading_self_closing3(
    b"<twig:foobar bar=\"baz\" {{...attr }} />",
    b"{{ component('foobar', { bar: 'baz', ...attr }) }}"
)]
#[case::component_attr_spreading_with_content1(b"<twig:foobar bar=\"baz\"{{...attr}}>content</twig:foobar>", b"{% component 'foobar' with { bar: 'baz', ...attr } %}{% block content %}content{% endblock %}{% endcomponent %}")]
#[case::component_attr_spreading_with_content2(b"<twig:foobar bar=\"baz\"{{ ...customAttrs }}>content</twig:foobar>", b"{% component 'foobar' with { bar: 'baz', ...customAttrs } %}{% block content %}content{% endblock %}{% endcomponent %}")]
#[case::component_attr_spreading_with_content3(b"<twig:foobar bar=\"baz\" {{ ...attr }}>content</twig:foobar>", b"{% component 'foobar' with { bar: 'baz', ...attr } %}{% block content %}content{% endblock %}{% endcomponent %}")]
#[case::component_attr_spreading_nested_hash(
    b"<twig:foobar bar=\"baz\" {{ ...{data: {id: 1}} }} />",
    b"{{ component('foobar', { bar: 'baz', ...{data: {id: 1}} }) }}"
)]
#[case::component_with_comment_line(b"<twig:foo \n   # bar  \n />", b"{{ component('foo') }}")]
#[case::component_with_comment_line_between_args(
    b"<twig:foo\n    # bar\n    bar=\"baz\"\n/>",
    b"{{ component('foo', { bar: 'baz' }) }}"
)]
#[case::component_with_comment_lines_between_args(
    b"<twig:foo\n    # comment\n    foo=\"foo\"\n    # comment\n    bar=\"bar\"\n/>",
    b"{{ component('foo', { foo: 'foo', bar: 'bar' }) }}"
)]
#[case::component_with_comment_line_containing_ending_tag(
    b"<twig:foo\n    # comment /></twig:foo>\n    bar=\"bar\"\n/>",
    b"{{ component('foo', { bar: 'bar' }) }}"
)]
#[case::component_with_comment_line_in_argument_value(
    b"<twig:foo\n    bar=\"# bar\"\n/>",
    b"{{ component('foo', { bar: '# bar' }) }}"
)]
#[case::dynamic_component_self_closing_static_is(
    b"<twig:component is=\"Alert\" />",
    b"{{ component('Alert') }}"
)]
#[case::dynamic_component_self_closing_static_is_with_attributes(
    b"<twig:component is=\"Alert\" type=\"success\" />",
    b"{{ component('Alert', { type: 'success' }) }}"
)]
#[case::dynamic_component_self_closing_dynamic_is(
    b"<twig:component :is=\"componentName\" />",
    b"{{ component(componentName) }}"
)]
#[case::dynamic_component_self_closing_dynamic_is_with_attributes(
    b"<twig:component :is=\"componentName\" type=\"success\" />",
    b"{{ component(componentName, { type: 'success' }) }}"
)]
#[case::dynamic_component_self_closing_is_with_twig_expression(
    b"<twig:component is=\"{{ componentName }}\" />",
    b"{{ component(componentName) }}"
)]
#[case::dynamic_component_self_closing_is_with_twig_expression_and_attributes(
    b"<twig:component is=\"{{ componentName }}\" type=\"success\" />",
    b"{{ component(componentName, { type: 'success' }) }}"
)]
#[case::dynamic_component_paired_static_is(
    b"<twig:component is=\"Alert\">content</twig:component>",
    b"{% component 'Alert' %}{% block content %}content{% endblock %}{% endcomponent %}"
)]
#[case::dynamic_component_paired_dynamic_is(
    b"<twig:component :is=\"componentName\">content</twig:component>",
    b"{% component (componentName) %}{% block content %}content{% endblock %}{% endcomponent %}"
)]
#[case::dynamic_component_paired_dynamic_is_with_attributes(b"<twig:component :is=\"componentName\" type=\"success\">content</twig:component>", b"{% component (componentName) with { type: 'success' } %}{% block content %}content{% endblock %}{% endcomponent %}")]
#[case::dynamic_component_paired_is_with_twig_expression(
    b"<twig:component is=\"{{ componentName }}\">content</twig:component>",
    b"{% component (componentName) %}{% block content %}content{% endblock %}{% endcomponent %}"
)]
#[case::dynamic_component_paired_dynamic_is_with_block(b"<twig:component :is=\"componentName\"><twig:block name=\"footer\">footer content</twig:block></twig:component>", b"{% component (componentName) %}{% block footer %}footer content{% endblock %}{% endcomponent %}")]
#[case::dynamic_component_dynamic_is_expression(
    b"<twig:component :is=\"prefix ~ i\" />",
    b"{{ component(prefix ~ i) }}"
)]
#[case::dynamic_component_without_is_treated_as_regular_component(
    b"<twig:component foo=\"bar\" />",
    b"{{ component('component', { foo: 'bar' }) }}"
)]
#[case::dynamic_component_without_is_no_attributes(
    b"<twig:component />",
    b"{{ component('component') }}"
)]
#[case::dynamic_component_nested_inside_other_component(b"<twig:foo><twig:component :is=\"componentName\" /></twig:foo>", b"{% component 'foo' %}{% block content %}{{ component(componentName) }}{% endblock %}{% endcomponent %}")]
#[case::dynamic_component_with_dynamic_attribute(
    b"<twig:component :is=\"componentName\" :myProp=\"someVar\" />",
    b"{{ component(componentName, { myProp: someVar }) }}"
)]
#[case::dynamic_component_with_boolean_attribute(
    b"<twig:component :is=\"componentName\" disabled />",
    b"{{ component(componentName, { disabled: true }) }}"
)]
#[case::dynamic_component_with_spread_attributes(
    b"<twig:component :is=\"componentName\" {{...attrs}} />",
    b"{{ component(componentName, { ...attrs }) }}"
)]
#[case::dynamic_component_paired_static_is_with_attributes(b"<twig:component is=\"Alert\" type=\"success\">content</twig:component>", b"{% component 'Alert' with { type: 'success' } %}{% block content %}content{% endblock %}{% endcomponent %}")]
#[case::dynamic_component_dynamic_is_array_access(
    b"<twig:component :is=\"components[0]\" />",
    b"{{ component(components[0]) }}"
)]
#[case::dynamic_component_dynamic_is_property_access(
    b"<twig:component :is=\"config.component\" />",
    b"{{ component(config.component) }}"
)]
#[case::dynamic_component_dynamic_is_ternary(
    b"<twig:component :is=\"condition ? 'Alert' : 'Warning'\" />",
    b"{{ component(condition ? 'Alert' : 'Warning') }}"
)]
#[case::dynamic_component_paired_with_nested_component(b"<twig:component :is=\"outer\"><twig:component :is=\"inner\" /></twig:component>", b"{% component (outer) %}{% block content %}{{ component(inner) }}{% endblock %}{% endcomponent %}")]
#[case::dynamic_component_paired_empty(
    b"<twig:component :is=\"componentName\"></twig:component>",
    b"{% component (componentName) %}{% endcomponent %}"
)]
#[case::dynamic_component_with_dashed_attribute(
    b"<twig:component :is=\"componentName\" data-action=\"foo#bar\" />",
    b"{{ component(componentName, { 'data-action': 'foo#bar' }) }}"
)]
#[case::component_with_comment_line_in_argument_array_value_is_kept(b"<twig:foo\n    bar=\"{{ {\n        a: 'b',\n        # comment\n        c: 'd'\n    } }}\"\n/>", b"{{ component('foo', { bar: ({\n        a: 'b',\n        # comment\n        c: 'd'\n    }) }) }}")]
fn testPreLex(#[case] input: &[u8], #[case] expected_output: &[u8]) {
    let mut lexer = TwigPreLexer::default();
    let output = lexer.pre_lex_components(input).unwrap();
    assert_eq!(
        String::from_utf8_lossy(expected_output),
        String::from_utf8_lossy(&output)
    );
}

/// `getInvalidSyntaxTests()`: a `SyntaxError` whose message contains the
/// expected one.
#[rstest]
#[case::component_with_unclosed_block(
    b"<twig:foo name=\"bar\">{% block a %}</twig:foo>",
    b"Expected closing tag \"</twig:foo>\" not found at line 1."
)]
#[case::unclosed_block_inside_slot(
    b"<twig:foo><twig:block name=\"bar\">{% block a %}</twig:block></twig:foo>",
    b"Expected closing tag \"</twig:foo>\" not found at line 1."
)]
#[case::mismatched_closing_tag_after_lines_of_text(
    b"<p>\n    text\n</p>\n<twig:foo>\n    text\n</twig:bar>",
    b"Expected closing tag '</twig:foo>' but found '</twig:bar>' at line 6."
)]
#[case::mismatched_closing_tag_after_multiline_block(
    b"<twig:foo>{%\nblock x\n%}y{% endblock %}\n</twig:bar>",
    b"Expected closing tag '</twig:foo>' but found '</twig:bar>' at line 4."
)]
#[case::mismatched_closing_tag_after_multiline_endblock(
    b"<twig:foo>{% block x %}y{%\nendblock\n%}\n</twig:bar>",
    b"Expected closing tag '</twig:foo>' but found '</twig:bar>' at line 4."
)]
#[case::mismatched_closing_tag_after_multiline_endembed(
    b"<twig:foo>a\n{% embed \"e\" %}\n{%\nendembed\n%}\n</twig:bar>",
    b"Expected closing tag '</twig:foo>' but found '</twig:bar>' at line 6."
)]
#[case::dynamic_component_empty_is(
    b"<twig:component is=\"\" />",
    b"The \"is\" attribute of \"<twig:component>\" must not be empty"
)]
#[case::dynamic_component_empty_dynamic_is(
    b"<twig:component :is=\"\" />",
    b"The \":is\" attribute of \"<twig:component>\" must not be empty"
)]
#[case::dynamic_component_static_is_with_empty_twig_expression(
    b"<twig:component is=\"{{ }}\" />",
    b"The \"is\" attribute of \"<twig:component>\" must not be empty"
)]
#[case::mismatched_closing_tag_inside_slot_after_lines(
    b"<twig:foo>\n<twig:block name=\"s\">\n\n<twig:bar></twig:baz>\n</twig:block></twig:foo>",
    b"Expected closing tag '</twig:bar>' but found '</twig:baz>' at line 4."
)]
#[case::unclosed_component_inside_slot(
    b"<twig:foo><twig:block name=\"s\">\n<twig:bar>\n</twig:block></twig:foo>",
    b"Expected closing tag '</twig:bar>' but found '</twig:block>' at line 3."
)]
#[case::slot_without_name(
    b"<twig:foo><twig:block>x</twig:block></twig:foo>",
    b"Expected block name at line 1."
)]
#[case::dynamic_attribute_shorthand_with_a_name_that_is_not_a_variable(
    b"<twig:foo :data-message />",
    b"Expected \"=\" after \":data-message\" when parsing the \"<twig:foo\" syntax at line 1."
)]
fn testPreLexThrowsExceptionOnInvalidSyntax(#[case] input: &[u8], #[case] expected_message: &[u8]) {
    let mut lexer = TwigPreLexer::default();
    let error = lexer.pre_lex_components(input).unwrap_err();
    assert_eq!(ErrorKind::Syntax, error.kind());
    let message = String::from_utf8_lossy(error.message()).into_owned();
    let expected = String::from_utf8_lossy(expected_message);
    assert!(message.contains(&*expected), "{message}");
}
