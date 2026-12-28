//! Port of `Symfony\UX\Css\Engine\SvgDataUri` (internal): Panda's
//! `svgToDataUri()` (packages/token-dictionary/src/mini-svg-uri.ts).
//!
//! Upstream: symfony/ux-css src/Engine/SvgDataUri.php

use php_value::url::rawurlencode;

use crate::engine::js_value;
use crate::preg;

/// `COLOR_NAMES`: the name of each color that is shorter than its hex form.
const COLOR_NAMES: [(&str, &str); 54] = [
    ("aqua", r"/#00ffff(ff)?(?!\w)|#0ff(f)?(?!\w)/i"),
    ("azure", r"/#f0ffff(ff)?(?!\w)/i"),
    ("beige", r"/#f5f5dc(ff)?(?!\w)/i"),
    ("bisque", r"/#ffe4c4(ff)?(?!\w)/i"),
    ("black", r"/#000000(ff)?(?!\w)|#000(f)?(?!\w)/i"),
    ("blue", r"/#0000ff(ff)?(?!\w)|#00f(f)?(?!\w)/i"),
    ("brown", r"/#a52a2a(ff)?(?!\w)/i"),
    ("coral", r"/#ff7f50(ff)?(?!\w)/i"),
    ("cornsilk", r"/#fff8dc(ff)?(?!\w)/i"),
    ("crimson", r"/#dc143c(ff)?(?!\w)/i"),
    ("cyan", r"/#00ffff(ff)?(?!\w)|#0ff(f)?(?!\w)/i"),
    ("darkblue", r"/#00008b(ff)?(?!\w)/i"),
    ("darkcyan", r"/#008b8b(ff)?(?!\w)/i"),
    ("darkgrey", r"/#a9a9a9(ff)?(?!\w)/i"),
    ("darkred", r"/#8b0000(ff)?(?!\w)/i"),
    ("deeppink", r"/#ff1493(ff)?(?!\w)/i"),
    ("dimgrey", r"/#696969(ff)?(?!\w)/i"),
    ("gold", r"/#ffd700(ff)?(?!\w)/i"),
    ("green", r"/#008000(ff)?(?!\w)/i"),
    ("grey", r"/#808080(ff)?(?!\w)/i"),
    ("honeydew", r"/#f0fff0(ff)?(?!\w)/i"),
    ("hotpink", r"/#ff69b4(ff)?(?!\w)/i"),
    ("indigo", r"/#4b0082(ff)?(?!\w)/i"),
    ("ivory", r"/#fffff0(ff)?(?!\w)/i"),
    ("khaki", r"/#f0e68c(ff)?(?!\w)/i"),
    ("lavender", r"/#e6e6fa(ff)?(?!\w)/i"),
    ("lime", r"/#00ff00(ff)?(?!\w)|#0f0(f)?(?!\w)/i"),
    ("linen", r"/#faf0e6(ff)?(?!\w)/i"),
    ("maroon", r"/#800000(ff)?(?!\w)/i"),
    ("moccasin", r"/#ffe4b5(ff)?(?!\w)/i"),
    ("navy", r"/#000080(ff)?(?!\w)/i"),
    ("oldlace", r"/#fdf5e6(ff)?(?!\w)/i"),
    ("olive", r"/#808000(ff)?(?!\w)/i"),
    ("orange", r"/#ffa500(ff)?(?!\w)/i"),
    ("orchid", r"/#da70d6(ff)?(?!\w)/i"),
    ("peru", r"/#cd853f(ff)?(?!\w)/i"),
    ("pink", r"/#ffc0cb(ff)?(?!\w)/i"),
    ("plum", r"/#dda0dd(ff)?(?!\w)/i"),
    ("purple", r"/#800080(ff)?(?!\w)/i"),
    ("red", r"/#ff0000(ff)?(?!\w)|#f00(f)?(?!\w)/i"),
    ("salmon", r"/#fa8072(ff)?(?!\w)/i"),
    ("seagreen", r"/#2e8b57(ff)?(?!\w)/i"),
    ("seashell", r"/#fff5ee(ff)?(?!\w)/i"),
    ("sienna", r"/#a0522d(ff)?(?!\w)/i"),
    ("silver", r"/#c0c0c0(ff)?(?!\w)/i"),
    ("skyblue", r"/#87ceeb(ff)?(?!\w)/i"),
    ("snow", r"/#fffafa(ff)?(?!\w)/i"),
    ("tan", r"/#d2b48c(ff)?(?!\w)/i"),
    ("teal", r"/#008080(ff)?(?!\w)/i"),
    ("thistle", r"/#d8bfd8(ff)?(?!\w)/i"),
    ("tomato", r"/#ff6347(ff)?(?!\w)/i"),
    ("violet", r"/#ee82ee(ff)?(?!\w)/i"),
    ("wheat", r"/#f5deb3(ff)?(?!\w)/i"),
    ("white", r"/#ffffff(ff)?(?!\w)|#fff(f)?(?!\w)/i"),
];

/// `encode()`.
#[must_use]
pub fn encode(svg: &str) -> String {
    let svg = svg.strip_prefix('\u{FEFF}').unwrap_or(svg);
    let mut body = js_value::collapse_whitespace(js_value::trim(svg));
    for (name, pattern) in COLOR_NAMES {
        body = preg::replace(pattern, name, &body);
    }
    let body = body.replace('"', "'");
    let payload = rawurlencode(body.as_bytes());

    let mut uri = "data:image/svg+xml,".to_owned();
    let mut rest = payload.as_slice();
    while let Some((&byte, tail)) = rest.split_first() {
        if byte == b'%'
            && let Some((escape, tail)) = tail.split_at_checked(2)
        {
            match escape {
                b"21" => uri.push('!'),
                b"2A" => uri.push('*'),
                b"27" => uri.push('\''),
                b"28" => uri.push('('),
                b"29" => uri.push(')'),
                b"20" => uri.push(' '),
                b"3D" => uri.push('='),
                b"3A" => uri.push(':'),
                b"2F" => uri.push('/'),
                _ => {
                    uri.push('%');
                    uri.extend(escape.iter().map(|b| char::from(b.to_ascii_lowercase())));
                }
            }
            rest = tail;
        } else {
            uri.push(char::from(byte));
            rest = tail;
        }
    }
    uri
}
