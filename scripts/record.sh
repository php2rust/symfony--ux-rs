#!/usr/bin/env bash
# Record vectors from real PHP (the oracle) for the Rust tests.
#
#   scripts/record.sh stimulus-bundle  crates/stimulus-bundle/tests/data/stimulus_bundle.json
#   scripts/record.sh twig-component-lexer  crates/ux-twig-component/tests/data/component_lexer.json
#   scripts/record.sh ux-icons-kernel  crates/ux-icons/tests/data/kernel.json
#   scripts/record.sh template-icon-finder  crates/ux-icons/tests/data/template_icon_finder.json
#   scripts/record.sh ux-icons-commands  crates/ux-icons/tests/data/commands.json
#   scripts/record.sh ux-icons-warm-listener  crates/ux-icons/tests/data/warm_listener.json
#   scripts/record.sh twig-component-objects crates/ux-twig-component/tests/data/objects.json
#   scripts/record.sh live-component-hydrator  crates/ux-live-component/tests/data/live_component_hydrator.json
#   scripts/record.sh live-component-subscriber  crates/ux-live-component/tests/data/live_component_subscriber.json
#   scripts/record.sh live-responder  crates/ux-live-component/tests/data/live_responder.json
#   scripts/record.sh live-component-kernel  crates/ux-live-component/tests/data/kernel.json
#   scripts/record.sh chartjs-kernel  crates/ux-chartjs/tests/data/kernel.json
#   scripts/record.sh react-kernel  crates/ux-react/tests/data/kernel.json
#   scripts/record.sh vue-kernel  crates/ux-vue/tests/data/kernel.json
#   scripts/record.sh dropzone-kernel  crates/ux-dropzone/tests/data/kernel.json
#   scripts/record.sh dropzone-form  crates/ux-dropzone/tests/data/dropzone_form.json
#   scripts/record.sh translator-kernel  crates/ux-translator/tests/data/kernel.json
#   scripts/record.sh translator-intl  crates/ux-translator/tests/data/intl_message_parser.json
#   scripts/record.sh translator-message-parameters  crates/ux-translator/tests/data/message_parameters.json
#   scripts/record.sh translator-dumper  crates/ux-translator/tests/data/translations_dumper.json
#   scripts/record.sh router-kernel  crates/ux-router/tests/data/kernel.json
#   scripts/record.sh calendar-link-kernel  crates/ux-calendar-link/tests/data/kernel.json
#   scripts/record.sh inspector-kernel      crates/ux-inspector/tests/data/kernel.json
#   scripts/record.sh stimulus-kernel       crates/stimulus-bundle/tests/data/kernel.json
#   scripts/record.sh map-live              crates/ux-map/tests/data/live.json
#   scripts/record.sh cropperjs-images      crates/ux-cropperjs/tests/data/images.json
#   scripts/record.sh cropperjs-kernel      crates/ux-cropperjs/tests/data/kernel.json
#   scripts/record.sh turbo-kernel          crates/ux-turbo/tests/data/kernel.json
#   scripts/record.sh notify-kernel         crates/ux-notify/tests/data/kernel.json
#   scripts/record.sh native-kernel         crates/ux-native/tests/data/kernel.json
#   scripts/record.sh autocomplete-kernel   crates/ux-autocomplete/tests/data/kernel.json
#   scripts/record.sh css-kernel            crates/ux-css/tests/data/kernel.json
#   scripts/record.sh upload-kernel         crates/ux-upload/tests/data/kernel.json
#   scripts/record.sh all
#
# Each target runs oracle/recorders/<recorder>.php in the oracle (Docker)
# and writes its JSON under the crate's tests/data/. The kernel recorders
# also need the Composer install of oracle/kernel/composer.json, made in
# upstream/kernel-vendor/ with the composer:2 image on first use (set
# CA_BUNDLE to a CA file for a proxy). The live component kernel has its
# own install (oracle/live-kernel/composer.json in
# upstream/live-kernel-vendor). Without Docker, set
# ORACLE=local to run the recorders with the PHP on the PATH (the file
# records the PHP version it was made with).
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
export MSYS_NO_PATHCONV=1
[[ -d upstream ]] || { echo "Fetch upstream first (scripts/fetch-upstream.sh)" >&2; exit 1; }

if [[ "${ORACLE:-docker}" == local ]]; then
    oracle() { ORACLE_WORK=$root php -d display_errors=stderr "$@"; }
else
    # The build log does not go into a recorder's JSON output.
    docker compose -f oracle/compose.yaml build php >&2
    oracle() { docker compose -f oracle/compose.yaml run --rm -T "${ORACLE_SERVICE:-php}" "$@"; }
fi

# record OUT RECORDER: run RECORDER, check that it wrote JSON, move it to OUT.
record() {
    local out=$1 tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle "oracle/recorders/$2" > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "entries")' "$tmp"
    mv "$tmp" "$out"
    echo "written to $out"
}

# The kernel recorders' Composer install (upstream/kernel-vendor, or DIR
# from oracle/SOURCE/composer.json). Set COMPOSER_PREFER_SOURCE=1 where
# GitHub's dist downloads need a token (git clones do not).
kernel_install() {
    local dir=${1:-upstream/kernel-vendor} source=${2:-kernel}
    [[ -f $dir/vendor/autoload.php ]] && return 0
    mkdir -p "$dir"
    cp "oracle/$source/composer.json" "$dir/composer.json"
    local ca=() prefer=()
    [[ -f ${CA_BUNDLE:-} ]] && ca=(-v "$CA_BUNDLE:/ca.crt:ro" -e SSL_CERT_FILE=/ca.crt -e GIT_SSL_CAINFO=/ca.crt -e COMPOSER_CAFILE=/ca.crt)
    [[ -n ${COMPOSER_PREFER_SOURCE:-} ]] && prefer=(--prefer-source)
    ${DOCKER:-docker} run --rm --network host -v "$root/$dir:/app" "${ca[@]}" -e HTTPS_PROXY -e https_proxy \
        -w /app composer:2 install "${prefer[@]}" --no-interaction --ignore-platform-reqs >&2
}

stimulus_bundle() { record crates/stimulus-bundle/tests/data/stimulus_bundle.json stimulus_bundle.php; }
twig_component_lexer() { record crates/ux-twig-component/tests/data/component_lexer.json twig_component_lexer.php; }
ux_icons_kernel() { kernel_install; record crates/ux-icons/tests/data/kernel.json ux_icons_kernel.php; }
ux_icons_commands() { kernel_install; record crates/ux-icons/tests/data/commands.json ux_icons_commands.php; }
ux_icons_warm_listener() { kernel_install; record crates/ux-icons/tests/data/warm_listener.json ux_icons_warm_listener.php; }
twig_component_objects() { kernel_install; record crates/ux-twig-component/tests/data/objects.json twig_component_objects.php; }
live_component_hydrator() { kernel_install; record crates/ux-live-component/tests/data/live_component_hydrator.json live_component_hydrator.php; }
live_component_subscriber() { kernel_install; record crates/ux-live-component/tests/data/live_component_subscriber.json live_component_subscriber.php; }
live_responder() { kernel_install; record crates/ux-live-component/tests/data/live_responder.json live_responder.php; }
live_component_kernel() { kernel_install upstream/live-kernel-vendor live-kernel; record crates/ux-live-component/tests/data/kernel.json live_component_kernel.php; }
# The kernels of tests/Kernel/TwigAppKernel.php (lib/twig_app_kernel.php),
# each on its package's own install.
twig_app_kernel() { kernel_install "upstream/$1-kernel-vendor" "$1-kernel"; record "crates/ux-$1/tests/data/kernel.json" "$1_kernel.php"; }
chartjs_kernel() { twig_app_kernel chartjs; }
react_kernel() { twig_app_kernel react; }
vue_kernel() { twig_app_kernel vue; }
dropzone_kernel() { twig_app_kernel dropzone; }
cropperjs_kernel() { twig_app_kernel cropperjs; }
map_kernel() { twig_app_kernel map; }
map_live() { kernel_install; record crates/ux-map/tests/data/live.json map_live.php; }
# PHP with GD (the service "gd").
cropperjs_images() { ORACLE_SERVICE=gd record crates/ux-cropperjs/tests/data/images.json cropperjs_images.php; }
translator_kernel() { kernel_install upstream/translator-kernel-vendor translator-kernel; record crates/ux-translator/tests/data/kernel.json translator_kernel.php; }
translator_intl() { kernel_install upstream/translator-kernel-vendor translator-kernel; record crates/ux-translator/tests/data/intl_message_parser.json translator_intl.php; }
translator_message_parameters() { kernel_install upstream/translator-kernel-vendor translator-kernel; record crates/ux-translator/tests/data/message_parameters.json translator_message_parameters.php; }
translator_dumper() { kernel_install upstream/translator-kernel-vendor translator-kernel; record crates/ux-translator/tests/data/translations_dumper.json translator_dumper.php; }
router_kernel() { kernel_install upstream/router-kernel-vendor router-kernel; record crates/ux-router/tests/data/kernel.json router_kernel.php; }
inspector_kernel() { kernel_install upstream/inspector-kernel-vendor inspector-kernel; record crates/ux-inspector/tests/data/kernel.json inspector_kernel.php; }
stimulus_kernel() { kernel_install upstream/stimulus-kernel-vendor stimulus-kernel; record crates/stimulus-bundle/tests/data/kernel.json stimulus_kernel.php; }
calendar_link_kernel() { kernel_install upstream/calendar-link-kernel-vendor calendar-link-kernel; record crates/ux-calendar-link/tests/data/kernel.json calendar_link_kernel.php; }
dropzone_form() { kernel_install upstream/dropzone-kernel-vendor dropzone-kernel; record crates/ux-dropzone/tests/data/dropzone_form.json dropzone_form.php; }
pagination_kernel() { kernel_install upstream/pagination-kernel-vendor pagination-kernel; record crates/ux-pagination/tests/data/kernel.json pagination_kernel.php; }
pagination_orm_classes() { kernel_install upstream/pagination-orm-vendor pagination-orm; record crates/ux-pagination/tests/data/orm_classes.json pagination_orm_classes.php; }
image_kernel() { kernel_install upstream/image-kernel-vendor image-kernel; record crates/ux-image/tests/data/kernel.json image_kernel.php; }
toolkit_kernel() { kernel_install upstream/toolkit-kernel-vendor toolkit-kernel; record crates/ux-toolkit/tests/data/kernel.json toolkit_kernel.php; }
toolkit_preview_kernel() { kernel_install upstream/toolkit-kernel-vendor toolkit-kernel; record crates/ux-toolkit/tests/data/preview_kernel.json toolkit_preview_kernel.php; }
toolkit_examples() { kernel_install upstream/toolkit-kernel-vendor toolkit-kernel; record crates/ux-toolkit/tests/data/component_examples.json toolkit_examples.php; }
turbo_kernel() { kernel_install upstream/turbo-kernel-vendor turbo-kernel; record crates/ux-turbo/tests/data/kernel.json turbo_kernel.php; }
turbo_orm_classes() { kernel_install upstream/pagination-orm-vendor pagination-orm; record crates/ux-turbo/tests/data/orm_classes.json turbo_orm_classes.php; }
turbo_templates() { kernel_install upstream/turbo-kernel-vendor turbo-kernel; record crates/ux-turbo/tests/data/create_template.json turbo_templates.php; }
css_kernel() { kernel_install upstream/css-kernel-vendor css-kernel; record crates/ux-css/tests/data/kernel.json css_kernel.php; }
upload_kernel() { kernel_install upstream/upload-kernel-vendor upload-kernel; record crates/ux-upload/tests/data/kernel.json upload_kernel.php; }
native_kernel() { kernel_install upstream/native-kernel-vendor native-kernel; record crates/ux-native/tests/data/kernel.json native_kernel.php; }
notify_kernel() { kernel_install upstream/notify-kernel-vendor notify-kernel; record crates/ux-notify/tests/data/kernel.json notify_kernel.php; }
autocomplete_kernel() { kernel_install upstream/autocomplete-kernel-vendor autocomplete-kernel; record crates/ux-autocomplete/tests/data/kernel.json autocomplete_kernel.php; }
template_icon_finder() { kernel_install; record crates/ux-icons/tests/data/template_icon_finder.json template_icon_finder.php; }

case "${1:-}" in
    stimulus-bundle) stimulus_bundle ;;
    twig-component-lexer) twig_component_lexer ;;
    ux-icons-kernel) ux_icons_kernel ;;
    template-icon-finder) template_icon_finder ;;
    ux-icons-commands) ux_icons_commands ;;
    ux-icons-warm-listener) ux_icons_warm_listener ;;
    twig-component-objects) twig_component_objects ;;
    live-component-hydrator) live_component_hydrator ;;
    live-component-subscriber) live_component_subscriber ;;
    live-responder) live_responder ;;
    live-component-kernel) live_component_kernel ;;
    chartjs-kernel) chartjs_kernel ;;
    react-kernel) react_kernel ;;
    vue-kernel) vue_kernel ;;
    dropzone-kernel) dropzone_kernel ;;
    dropzone-form) dropzone_form ;;
    translator-kernel) translator_kernel ;;
    translator-intl) translator_intl ;;
    translator-message-parameters) translator_message_parameters; translator_dumper ;;
    translator-dumper) translator_dumper ;;
    router-kernel) router_kernel ;;
    calendar-link-kernel) calendar_link_kernel ;;
    inspector-kernel) inspector_kernel ;;
    stimulus-kernel) stimulus_kernel ;;
    map-kernel) map_kernel ;;
    pagination-kernel) pagination_kernel ;;
    pagination-orm-classes) pagination_orm_classes ;;
    cropperjs-kernel) cropperjs_kernel ;;
    cropperjs-images) cropperjs_images ;;
    map-live) map_live ;;
    image-kernel) image_kernel ;;
    toolkit-kernel) toolkit_kernel ;;
    toolkit-examples) toolkit_examples ;;
    toolkit-preview-kernel) toolkit_preview_kernel ;;
    turbo-kernel) turbo_kernel ;;
    turbo-templates) turbo_templates ;;
    turbo-orm-classes) turbo_orm_classes ;;
    notify-kernel) notify_kernel ;;
    native-kernel) native_kernel ;;
    autocomplete-kernel) autocomplete_kernel ;;
    css-kernel) css_kernel ;;
    upload-kernel) upload_kernel ;;
    all) stimulus_bundle; twig_component_lexer; twig_component_objects; ux_icons_kernel; template_icon_finder; ux_icons_commands; ux_icons_warm_listener; live_component_hydrator; live_component_subscriber; live_responder; live_component_kernel; chartjs_kernel; react_kernel; vue_kernel; dropzone_kernel; dropzone_form; translator_kernel; translator_intl; translator_message_parameters; router_kernel; calendar_link_kernel; inspector_kernel; stimulus_kernel; map_kernel; pagination_kernel; pagination_orm_classes; cropperjs_kernel; cropperjs_images; map_live; image_kernel; toolkit_kernel; toolkit_examples; toolkit_preview_kernel; turbo_kernel; turbo_templates; turbo_orm_classes; notify_kernel; autocomplete_kernel; native_kernel; css_kernel; upload_kernel ;;
    *) echo "usage: scripts/record.sh stimulus-bundle|twig-component-lexer|twig-component-objects|ux-icons-kernel|template-icon-finder|ux-icons-commands|live-component-hydrator|live-component-subscriber|live-responder|live-component-kernel|chartjs-kernel|react-kernel|vue-kernel|dropzone-kernel|dropzone-form|translator-kernel|translator-intl|translator-message-parameters|translator-dumper|router-kernel|calendar-link-kernel|inspector-kernel|stimulus-kernel|map-kernel|pagination-kernel|pagination-orm-classes|cropperjs-kernel|cropperjs-images|map-live|image-kernel|toolkit-kernel|toolkit-examples|toolkit-preview-kernel|turbo-kernel|turbo-templates|turbo-orm-classes|notify-kernel|autocomplete-kernel|native-kernel|css-kernel|upload-kernel|all" >&2; exit 2 ;;
esac
