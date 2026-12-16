"""Page layouts for browser view comparisons and footer cover tests."""

from measure_pages import repro_page

ROW = "<li class=msg>Note {n}</li>"
PICTURE = (
    '<li class=msg><img alt=Photo width=240 height=160 src="data:image/svg+xml,'
    "%3Csvg xmlns='http://www.w3.org/2000/svg' width='240' height='160'%3E"
    "%3Crect width='240' height='160' fill='%23c9d6ea'/%3E%3C/svg%3E\">"
    "<div class=acts><button type=button>Save</button><button type=button>Share</button></div></li>"
)
CSS = (
    "body{margin:0;font:16px/1.5 system-ui,sans-serif;color:#1d1d1f;background:#fff}"
    "h1,p,ol,label{margin:0}"
    ".app{display:flex;height:100vh}"
    "nav{flex:none;width:240px;padding:24px;box-sizing:border-box;border-right:1px solid #d1d5db}"
    "nav a{display:block;padding:12px 0;color:#1d1d1f}"
    "main{flex:1;min-width:0;display:flex;flex-direction:column}"
    ".top{flex:none;display:flex;justify-content:space-between;align-items:center;padding:16px 24px}"
    ".top.stacked{flex-direction:column;align-items:flex-start;gap:8px;padding-bottom:24px}.top.stacked .acts{padding-top:0}"
    "h1{font-size:28px;font-weight:700}"
    ".list{flex:1;min-height:0;overflow-y:auto;list-style:none;padding:0 24px}"
    ".msg{padding:12px 0}"
    "img{display:block}"
    ".acts{display:flex;gap:8px;padding-top:8px}"
    "button{min-width:88px;min-height:44px;font:inherit;border:1px solid #9ca3af;border-radius:8px;background:#fff;color:#1d1d1f}"
    "button:active{background:#e5e7eb}"
    ".composer{flex:none;display:flex;flex-direction:column;gap:8px;padding:16px 24px;border-top:1px solid #d1d5db}"
    "textarea,input{font:inherit;min-height:44px;box-sizing:border-box;border:1px solid #9ca3af;border-radius:8px;padding:8px}"
)


CHART = (
    "<li class=msg><svg role=img aria-label=Trend width=240 height=160 viewBox='0 0 240 160'>"
    "<rect width=240 height=160 fill=#c9d6ea /></svg>"
    "<div class=acts><button type=button>Save</button><button type=button>Share</button></div></li>"
)
TOAST = "<p class=toast role=status>Saved</p>"
TOAST_CSS = ".toast{position:fixed;right:0;bottom:0;width:1040px;padding:24px;background:#1d1d1f;color:#fff}"


BAR_LAYOUT_CASES = {
    "inner-pane": (
        "fixed",
        "html{overflow:hidden}main{height:900px;overflow:auto}main::after{content:'';display:block;height:500px}",
    ),
    "sticky-over-pane": (
        "sticky",
        "html{overflow:hidden}main{height:900px;overflow:auto}main::after{content:'';display:block;height:500px}",
    ),
    "scrolling-body": (
        "sticky",
        "html{overflow:hidden}body{height:900px;overflow:auto}",
    ),
    "sticky-heading": ("fixed", "p{position:sticky;top:64px}"),
    "compact-nav": ("fixed", ".bar{width:240px;margin-inline:auto}"),
    "bottom-sticky-label": ("fixed", "p{position:sticky;bottom:0}"),
    "bottom-sticky-label-with-margin": (
        "fixed",
        "p{position:sticky;bottom:0;margin-bottom:32px}",
    ),
    "transparent-wrapper": (
        "fixed",
        ".bar span{position:absolute;top:-2px;height:64px;inset-inline:0}",
    ),
    "translated-bar": (
        "fixed",
        ".bar{top:100%;bottom:auto;transform:translateY(-100%)}",
    ),
    "horizontal-snap": ("fixed", "html{scroll-snap-type:x mandatory}"),
    "flex-column": (
        "sticky",
        "body{display:flex;flex-direction:column}main,.bar{flex:none}",
    ),
    "flex-gap": (
        "sticky",
        "body{display:flex;flex-direction:column;gap:48px}main{height:854px}main,.bar{flex:none}",
    ),
    "auto-height-calculated-gap": (
        "sticky",
        "body{display:flex;flex-direction:column;gap:calc(4% + 48px)}main{height:854px}main,.bar{flex:none}",
    ),
    "identity-transform": ("sticky", "main{transform:translateZ(0)}"),
    "boxless-layout": ("sticky", ".layout{display:contents}"),
    "boxless-footer": ("sticky", ".footer-layout{display:contents}"),
    "horizontal-translation": ("sticky", "main{translate:8px 0}"),
    "vertical-translation": ("sticky", "main{translate:0 8px}"),
    "vertical-transform": ("sticky", "main{transform:translateY(8px)}"),
    "relative-offset": ("sticky", "main{position:relative;top:8px}"),
    "contained-body-scroll": (
        "sticky",
        "body{height:100vh;overflow:auto;contain:layout}",
    ),
    "contained-body-absolute": (
        "sticky",
        "body{height:100vh;overflow:auto;contain:layout}p{position:absolute;top:856px;inset-inline:0}",
    ),
    "positive-margin": ("sticky", "main{height:854px;margin-bottom:48px}"),
    "body-scroll-with-clipped-root-x": (
        "fixed",
        "html{overflow-x:clip}body{height:900px;overflow-y:auto}",
    ),
    "boxless-overflow": ("sticky", ".footer-layout{display:contents;overflow:auto}"),
    "percentage-flex-gap": (
        "sticky",
        "body{display:flex;flex-direction:column;height:1200px;gap:4%}main{height:854px}main,.bar{flex:none}",
    ),
    "footer-first-in-dom": (
        "sticky",
        "body{display:flex;flex-direction:column}main,.bar{flex:none}.bar{order:1}",
    ),
    "page-scroll-with-clipped-root-x": (
        "fixed",
        "html{overflow-x:clip}body{overflow:hidden}",
    ),
    "delegated-click": ("fixed", ""),
    "percentage-flex-height": (
        "sticky",
        "html{height:1200px}body{display:flex;flex-direction:column;height:100%;gap:4%}main{height:854px}main,.bar{flex:none}",
    ),
    "percentage-flex-child": (
        "sticky",
        "body{display:flex;flex-direction:column;height:1200px}.flex-shell{flex:1;display:flex;flex-direction:column;gap:4%}main{height:854px}main,.bar{flex:none}",
    ),
    "definite-flex-basis": (
        "sticky",
        "body{display:flex;flex-direction:column;height:1200px}.flex-shell{flex:0 0 1000px;display:flex;flex-direction:column;row-gap:5%}main{height:854px}main,.bar{flex:none}",
    ),
    "calculated-flex-height": (
        "sticky",
        "body{height:1200px}.flex-shell{height:calc(100% - 64px);display:flex;flex-direction:column;row-gap:5%}main{height:854px}main,.bar{flex:none}",
    ),
}


GENERATED_COVER_CASES = {
    "positioned-note": 'p{position:relative}p::after{content:"More";position:absolute;top:100%;left:0;height:30px}',
    "descendant-note": 'p{position:relative}p span::after{content:"More";position:absolute;top:100%;left:0;height:30px}',
    "raised-bar-paint": '.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}',
    "negative-ancestor-inset": '.bar{clip-path:inset(-24px 0 0)}.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}',
    "raised-child-paint": '.bar span{position:absolute;inset:0}.bar span::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}',
    "paint-on-static-child": '.bar span::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}',
    "paint-on-translated-child": '.bar span{width:100%;height:60px;translate:0 -24px}.bar span::before{content:"";position:absolute;top:0;inset-inline:0;height:24px;background:#fff}',
    "translated-paint": '.bar::before{content:"";position:absolute;top:0;translate:0 -100%;inset-inline:0;height:24px;background:#fff}',
    "calculated-translate": '.bar::before{content:"";position:absolute;top:0;translate:0 calc(-100% + 1px);inset-inline:0;height:24px;background:#fff}',
    "transformed-paint": '.bar::before{content:"";position:absolute;top:0;transform:translateY(-100%);inset-inline:0;height:24px;background:#fff}',
    "scaled-paint": 'body{min-height:970px}.bar::before{content:"";position:absolute;top:-24px;scale:1 2;transform-origin:bottom;inset-inline:0;height:24px;background:#fff}',
    "matrix-scaled-paint": 'body{min-height:970px}.bar::before{content:"";position:absolute;top:-24px;transform:scaleY(2);transform-origin:bottom;inset-inline:0;height:24px;background:#fff}',
    "blurred-paint": '.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;backdrop-filter:blur(12px);pointer-events:none}',
    "fixed-child": ".bar{overflow:hidden}.bar span{position:fixed;bottom:60px;inset-inline:0;height:24px;background:#fff}",
    "fixed-paint": '.bar{overflow:hidden}.bar::before{content:"";position:fixed;bottom:60px;inset-inline:0;height:24px;background:#fff}',
    "fixed-paint-in-filter": '.bar{backdrop-filter:blur(2px)}.bar::before{content:"";position:fixed;top:-24px;inset-inline:0;height:24px;background:#fff}',
    "connected-paint-bands": 'main{height:980px}.bar::before,.bar::after{content:"";position:absolute;inset-inline:0;background:#fff}.bar::before{top:-30px;height:30px}.bar::after{top:-70px;height:40px}',
    "scaled-bar-clip": "main{height:926px}p{translate:0 16px}.bar{height:120px;scale:1 .5;transform-origin:bottom;clip-path:inset(40px 0 0)}",
}


TRAILING_STRIP = (
    ".bar{display:block;background:none}.bar span{display:block;height:12px}"
    '.bar::after{content:"";display:block;width:100%;height:48px;background:#fff}'
)
GENERATED_CLEAR_CASES = {
    "clipped-trailing-strip": "main{height:900px}"
    + TRAILING_STRIP
    + ".bar::after{clip-path:inset(100%)}",
    "hidden-trailing-strip": "main{height:900px}" + TRAILING_STRIP + ".bar{opacity:0}",
    "hidden-generated-label": 'main{height:900px}p{text-align:center}.bar{display:block;background:none;opacity:0;text-align:center;padding-top:18px}.bar::before{content:"Menu";display:block}.bar span{visibility:hidden}',
    "legacy-clip-on-footer": "main{height:930px}p{translate:0 16px}.bar{clip:rect(24px,auto,auto,0px)}.bar span{visibility:hidden}",
    "legacy-clip-on-footer-child": "main{height:930px}p{translate:0 16px}.bar{background:none}.bar span{position:absolute;inset:0;background:#fff;clip:rect(24px,auto,auto,0px);color:transparent}",
    "legacy-clip-on-footer-part": 'main{height:930px}p{translate:0 16px}.bar{background:none}.bar span{visibility:hidden}.bar::after{content:"";position:absolute;inset:0;background:#fff;clip:rect(24px,auto,auto,0px)}',
    "legacy-clip-on-footer-shadow": "main{height:930px}p{translate:0 16px}.bar{clip:rect(24px,auto,auto,0px);box-shadow:0 -24px #fff}.bar span{visibility:hidden}",
    "invisible-fixed-control": "main{height:900px}.bar.direct{opacity:0;width:100%;height:60px;background:#fff}",
    "native-input-label-outside-text": "main{height:900px}input.bar.direct{width:100%;border:0;background:none;color:#111;text-align:right}",
    "fixed-control-border-outside-text": "main{height:900px}.bar.direct{width:100%;height:60px;border:0;border-right:24px solid #111;background:transparent;color:transparent}",
    "sole-control-border-outside-text": "main{height:900px}.bar{background:none}.bar button{width:100%;height:60px;border:0;border-right:24px solid #111;background:transparent;color:transparent}",
    "clipped-footer-label": 'main{height:900px}p{text-align:center}.bar{display:block;background:none;text-align:center;padding-top:18px}.bar::before{content:"Menu";display:block;clip-path:inset(100%)}.bar span{visibility:hidden}',
    "standalone-paint-in-another-column": "main{height:900px}.bar{background:none;text-align:right}.bar button,.bar.direct{width:100%;height:60px;text-align:right;background:linear-gradient(#333,#333) right top/24px 24px no-repeat transparent;border:0;color:#111}",
    "fixed-control-paint-in-another-column": "main{height:900px}.bar.direct{width:100%;height:60px;text-align:right;background:linear-gradient(#333,#333) right top/24px 24px no-repeat transparent;border:0;color:#111}",
    "right-aligned-generated-label": 'main{height:900px}.bar{display:block;background:none;text-align:right}.bar::before{content:"Menu";display:block}.bar span{visibility:hidden}',
    "paint-next-to-text": 'main{height:900px}p{margin-left:128px}.bar{background:none}.bar::before{content:"";position:absolute;inset:0 auto 0 0;width:128px;background:#111}',
    "wordmark-background-clip": "main{height:900px}.bar{display:block;text-align:center;background:linear-gradient(#111,#111);background-clip:text;color:transparent}.bar span{color:transparent}",
    "layered-background": "main{height:930px}.bar{box-sizing:border-box;border-top:24px solid transparent;background-color:#fff;background-image:linear-gradient(#333,#333),none;background-size:20px 10px,auto;background-repeat:no-repeat;background-position:right top;background-origin:border-box;background-clip:border-box,padding-box}",
    "scaled-bar-paint": 'main{height:970px}.bar{height:120px;scale:1 .5;transform-origin:bottom}.bar::before{content:"";position:absolute;top:-48px;inset-inline:0;height:48px;background:#fff}',
    "clipped-note": 'p{position:relative;overflow:hidden}p::after{content:"More";position:absolute;top:100%;left:0;height:30px}',
    "moving-fixed-note": 'p{transform:translateZ(0)}p::after{content:"More";position:fixed;top:0;left:0;height:24px}',
    "clipped-fixed-note": 'p::after{content:"More";position:fixed;top:880px;left:0;height:20px;clip-path:inset(100% 0 0)}',
    "raised-border": '.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:0;border-top:24px solid #fff}p{translate:0 -32px}',
    "padded-clipped-note": 'p{position:relative;overflow:hidden;padding-bottom:30px}p::after{content:"More";position:absolute;top:100%;left:0;height:30px}',
    "clipped-paint": '.bar{overflow:hidden}.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}',
    "paint-containment": '.bar{contain:paint}.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}',
    "calculated-inset": 'main{height:943px}.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff;clip-path:inset(calc(50% + 10px) 0 0)}',
    "invisible-paint": '.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff;opacity:0}',
    "ancestor-clip": '.bar{clip-path:inset(0)}.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}',
    "centred-paint": 'p{width:600px}.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;width:120px;margin-inline:auto;height:24px;background:#fff}',
    "clipped-generated-label": 'p{position:relative;overflow-x:clip}p::after{content:"More";position:absolute;top:100%;left:100%;width:80px;height:30px}',
    "own-painted-clip": '.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff;clip-path:inset(24px 0 0)}',
    "collapsed-painted-clip": '.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff;clip-path:circle(0px at center)}',
    "collapsed-painted-scale": '.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff;scale:0}',
    "collapsed-painted-transform": '.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff;transform:scale(0)}',
    "calculated-background-position": ".bar{background-color:transparent;background-image:linear-gradient(#111,#111);background-size:20px 24px;background-repeat:no-repeat;background-position:calc(100% - 16px) 0}",
    "own-note-clip": 'p{position:relative}p::after{content:"More";position:absolute;top:100%;left:0;width:80px;height:30px;clip-path:inset(100% 0 0)}',
    "invisible-blurred-bar": "main{height:900px}.bar{background:none;backdrop-filter:blur(12px);opacity:0}",
    "lower-painted-toolbar": '.bar{height:100px;background:none}.bar::before{content:"";position:absolute;inset:auto 0 0;height:50px;background:#fff}',
    "static-marker-above-bar": 'html{overflow:hidden}body{position:relative;height:900px}main{height:900px;overflow:auto}main::after{content:"";display:block;height:500px}p::after{content:"Older";position:absolute;top:800px;left:0;height:16px}',
    "marker-fixed-in-pane": 'html{overflow:hidden}main{height:900px;overflow:auto;transform:translateZ(0)}main::after{content:"";display:block;height:500px}p::after{content:"Older";position:fixed;top:880px;left:0;height:16px}',
    "padding-box-background": "main{height:930px}p{translate:0 16px}.bar{height:60px;box-sizing:border-box;border-top:24px solid transparent;background-clip:padding-box}",
    "content-box-clip": "main{height:930px}p{translate:0 16px}.bar{box-sizing:border-box;padding-top:24px;clip-path:inset(0) content-box}",
    "fully-clipped-line": "main{height:930px}p{height:80px;clip-path:inset(32px 0 0)}",
    "padding-box-paint": '.bar::before{content:"";position:absolute;inset:-24px 0 0;box-sizing:border-box;border-top:24px solid transparent;background:#fff;background-clip:padding-box}',
    "edge-shadow-only": ".bar{background:none;box-shadow:inset 0 1px 2px #333}main{height:910px}",
    "shadow-clearance": "main{height:948px}.bar{box-shadow:0 -24px 2px #fff}",
    "small-background-logo": "main{height:900px}.bar{background:linear-gradient(white,white) right center / 80px 36px no-repeat}",
    "clipped-decoration": '.bar span{position:absolute;right:0;overflow:hidden;width:40px}.bar span::before{content:"";display:block;width:20px;height:12px;box-shadow:0 0 3px #222}',
    "paint-outside-line": "main{height:900px}.bar{background:none}.bar span{position:absolute;inset:0 0 0 40%;background:#fff}",
    "notice-outside-line": "main{height:900px}.bar{background:none}.bar [role=status]{position:absolute;inset:0 0 0 40%;background:#fff;pointer-events:none}",
    "sole-button-with-divider": '.bar{background:none;border-top:4px solid #222;box-sizing:border-box}.bar span{display:none}.bar::after{content:"";position:absolute;inset:0;pointer-events:none}p{translate:0 -26px}',
    "ghost-button-with-inset-divider": ".bar{background:none;box-shadow:inset 0 32px #222}.bar button{width:100%;height:60px;background:none;border:0;text-align:right}",
}


STICKY_FLEX = (
    "body{height:1200px;display:flex;flex-direction:column}main,.bar{flex:none}"
)
RAISED_PAINT = '.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}'
STICKY_TRAVEL_CASES = {
    "distributed": (856, 880, STICKY_FLEX + "body{justify-content:space-between}"),
    "padded": (
        852,
        850,
        STICKY_FLEX + "body{box-sizing:border-box;padding-bottom:200px;gap:4%}",
    ),
    "calculated-gap": (856, 880, STICKY_FLEX + "body{row-gap:calc(4% + 8px)}"),
    "clamped-gap": (856, 880, STICKY_FLEX + "body{row-gap:clamp(16px, 4%, 64px)}"),
    "gap-with-minimum": (856, 880, STICKY_FLEX + "body{row-gap:max(16px, 4%)}"),
    "gap-with-maximum": (856, 880, STICKY_FLEX + "body{row-gap:min(64px, 4%)}"),
    "space-around": (760, 760, STICKY_FLEX + "body{justify-content:space-around}"),
    "trailing-notice": (
        856,
        880,
        STICKY_FLEX + "body{justify-content:space-between}aside{height:40px;flex:none}",
    ),
    "collapsed-margin": (856, 1400, "main{height:auto}p{margin:0 0 48px}"),
    "clipped-collapsed-margin": (
        856,
        1400,
        "main{height:auto;overflow:clip}p{margin:0 0 48px}",
    ),
    "scaled-sticky": (
        856,
        880,
        STICKY_FLEX + ".bar{height:120px;scale:1 .5;transform-origin:bottom}",
    ),
    "preceding-text-notice": (856, 880, "body{min-height:1000px}"),
    "normal-line-notice": (856, 880, "body{min-height:1000px;line-height:normal}"),
    "tall-line-notice": (
        856,
        880,
        "body{min-height:1100px;line-height:80px}p,.bar span{line-height:24px}.bar::before{top:-64px;height:64px}",
    ),
    "tall-inline-notice": (
        856,
        880,
        "body{min-height:1100px;line-height:80px}a,p,.bar span{line-height:24px}.bar::before{top:-64px;height:64px}",
    ),
    "tall-inline-block-notice": (
        856,
        880,
        "body{min-height:1100px;line-height:80px}a,p,.bar span{line-height:24px}a{display:inline-block}.bar::before{top:-64px;height:64px}",
    ),
    "padded-inline-block-notice": (
        856,
        880,
        "body{min-height:1100px;line-height:80px}a,p,.bar span{line-height:24px}a{display:inline-block;padding-bottom:30px}.bar::before{top:-64px;height:64px}",
    ),
    "thumbnail-inline-notice": (
        856,
        880,
        "body{min-height:1100px;line-height:24px}body>i{display:inline-block;width:32px;height:80px;vertical-align:middle}.bar::before{top:-64px;height:64px}",
    ),
    "trailing-generated-spacer": (
        856,
        920,
        "body{min-height:1040px;display:flex;flex-direction:column}main,.bar{flex:none}body::after{content:'';height:30px;flex:none}",
    ),
    "translated-percent": (856, 920, "body{min-height:1040px}main{translate:0 1%}"),
    "independent-tray": (
        856,
        890,
        'body{min-height:1050px}.bar::before{display:none}.bar::after{content:"";position:fixed;bottom:60px;inset-inline:0;height:24px;background:#fff}',
    ),
}


def clipped_footer_host_page(surface: str) -> str:
    row, height, edge = (856, 940, 840) if surface == "raised" else (872, 930, 864)
    page = bar_page(
        row,
        height=height,
        style=(RAISED_PAINT if surface == "raised" else "")
        + f".host{{position:absolute;inset:{edge}px 0 0;clip-path:inset(0)}}",
    )
    return page.replace("<nav", "<div class=host><nav").replace(
        "</nav>", "</nav></div>"
    )


STICKY_NOTICES = {
    "trailing-notice": ("</nav>", "</nav><aside>Privacy</aside>"),
    "preceding-text-notice": ("</main>", "</main>Privacy"),
    "normal-line-notice": ("</main>", "</main>Privacy"),
    "tall-line-notice": ("</main>", "</main>Privacy"),
    "tall-inline-notice": ("</main>", "</main><a href=#privacy>Privacy</a>"),
    "tall-inline-block-notice": ("</main>", "</main><a href=#privacy>Privacy</a>"),
    "padded-inline-block-notice": ("</main>", "</main><a href=#privacy>Privacy</a>"),
    "thumbnail-inline-notice": (
        "</main>",
        "</main><i></i><a href=#privacy>Privacy</a>",
    ),
}


def bar_page(
    row: int,
    *,
    height: int = 1400,
    edge: str = "bottom",
    position: str = "fixed",
    nested: bool = False,
    rows: str = "",
    style: str = "",
) -> str:
    body = (
        f"<main><div style='height:{row}px'></div>{rows}<p>Recent activity</p></main>"
        "<nav class=bar><span>Menu</span></nav>"
    )
    css = (
        f"main{{height:{height}px}}.bar{{position:{position};{edge}:0;"
        "inset-inline:0;height:60px;background:#fff;z-index:1;display:grid;place-items:center}"
    )
    if nested:
        body = f"<section class=list>{body}</section>"
        css += ".list{margin:100px 24px;height:400px;overflow:auto}"
    return repro_page(body, css + style)


PERMANENT_PAINT_PAGES = {
    "native-submit-label": bar_page(
        860,
        height=900,
        style="p{text-align:center}input.bar{width:100%;border:0;background:none;color:#111}",
    ).replace(
        "<nav class=bar><span>Menu</span></nav>",
        "<input class=bar type=submit value=Checkout>",
    ),
    "native-default-submit-label": bar_page(
        860,
        height=900,
        style="p{text-align:center}input.bar{width:100%;border:0;background:none;color:#111}",
    ).replace(
        "<nav class=bar><span>Menu</span></nav>", "<input class=bar type=submit>"
    ),
    "translated-text-note": bar_page(
        856,
        height=978,
        style='p::after{content:"Details";display:block;translate:0 24px}',
    ),
    "anchored-marker": bar_page(
        856,
        style='html{overflow:hidden}body{position:relative;height:900px}main{height:900px;overflow:auto}main::after{content:"";display:block;height:500px}p::after{content:"Disclaimer";position:absolute;top:884px;left:0;height:16px}',
    ),
    "blurred-bar": bar_page(
        872, height=920, style=".bar{background:none;backdrop-filter:blur(12px)}"
    ),
    "inline-badge": bar_page(
        856,
        position="sticky",
        style=RAISED_PAINT
        + "body{min-height:1000px}main{height:auto}.badge{display:inline-block;width:1px;height:1px;margin-bottom:32px;vertical-align:top}",
    ).replace("activity</p>", "activity<span class=badge></span></p>"),
    "detached-left-toast": bar_page(
        800,
        style="p{width:400px}.bar{width:240px;margin-inline:auto}.bar span,.rail{position:absolute;background:#fff}.bar span{left:-520px;top:-60px;width:560px;height:40px}.rail{left:120px;top:-80px;width:480px;height:80px}",
    ).replace("<span>Menu", "<div class=rail></div><span>Menu"),
    "footer-divider": bar_page(
        832,
        height=906,
        style=".bar{background:none;box-sizing:border-box;border-top:8px solid #222}",
    ),
    "divider-above-midpoint": bar_page(
        840,
        height=900,
        style=".bar{background:none;box-sizing:border-box;border-top:8px solid #222}",
    ),
    "toast-in-transparent-footer": bar_page(
        806,
        style=".bar{height:100px;background:none}.bar span,.toolbar{position:absolute;inset-inline:0;background:#fff}.bar span{top:5px;height:24px}.toolbar{bottom:0;height:50px}",
    ).replace("<span>Menu", "<div class=toolbar></div><span>Saved"),
    "visible-tray-in-hidden-footer": bar_page(
        856,
        height=940,
        style=".bar{visibility:hidden}.bar span{visibility:visible;position:absolute;top:-24px;inset-inline:0;height:84px;background:#fff}",
    ),
    "anchored-fragment": bar_page(
        856,
        style='html{overflow:hidden}body{position:relative;height:900px}main{height:900px;overflow:auto}main::after{content:"";display:block;height:500px}.status{position:absolute;top:800px;left:0;line-height:25px}',
    ).replace("activity</p>", "activity<span class=status>Saved<br>Waiting</span></p>"),
    "invisible-hit-over-footer": bar_page(
        872, height=920, style=".bar span{opacity:0;position:absolute;inset:0}"
    ),
    "translucent-parent-and-footer": bar_page(
        872, height=920, style="body,.bar{background:rgba(20,20,20,.5)}"
    ),
    "inset-toolbar-shadow": bar_page(
        872, height=900, style=".bar{background:none;box-shadow:inset 0 -60px 0 #222}"
    ).replace("<span>Menu</span>", '<a href="#one">One</a><a href="#two">Two</a>'),
    "inset-child-shadow": bar_page(
        872,
        height=900,
        style=".bar{background:none}.bar span{position:absolute;inset:0;box-shadow:inset 0 -60px 0 #222}",
    ),
    "inert-tray": bar_page(
        856,
        height=940,
        style=".tray{position:absolute;inset:-24px 0 auto;height:84px;background:#fff}",
    ).replace("<span>Menu", "<div class=tray inert></div><span>Menu"),
    "opaque-outer-shadow": bar_page(
        856, height=940, style=".bar{box-shadow:0 -24px 0 #fff}"
    ),
    "raised-flow-paint": bar_page(
        856,
        height=940,
        style='.bar{display:flex;flex-direction:column;align-items:stretch}.bar::before{content:"";flex:none;height:24px;background:#fff;transform:translateY(-100%)}',
    ),
    "negative-margin-paint": bar_page(
        856,
        height=940,
        style='.bar{display:flex;flex-direction:column;align-items:stretch}.bar::before{content:"";flex:none;height:24px;margin-top:-24px;background:#fff}',
    ),
    "anonymous-flex-notice": bar_page(
        856,
        height=880,
        position="sticky",
        style=RAISED_PAINT
        + "body{height:1000px;display:flex;flex-direction:column;justify-content:space-between}main,.bar{flex:none}",
    ).replace("</nav>", "</nav>Privacy"),
    "flex-generated-spacer": bar_page(
        856,
        height=880,
        position="sticky",
        style=RAISED_PAINT
        + 'body{height:1000px;display:flex;flex-direction:column;justify-content:space-between}main,.bar,body::after{flex:none}body::after{content:"";height:30px}',
    ),
    "raised-rotated-paint": bar_page(
        856, height=940, style=RAISED_PAINT + ".bar::before{rotate:1deg}"
    ),
    "scaled-svg-clip": bar_page(
        820,
        height=930,
        style=".bar svg{position:absolute;top:-84px;inset-inline:0;width:100%;height:168px;transform:scaleY(.5);transform-origin:top}.bar rect{clip-path:inset(80px 0 0)}",
    ).replace(
        "<span>Menu",
        "<svg aria-hidden=true><rect width='100%' height='100%' fill='#fff'/></svg><span>Menu",
    ),
    "outer-scaled-svg-clip": bar_page(
        820,
        height=930,
        style=".bar svg{position:absolute;top:-84px;inset-inline:0;width:100%;height:168px;transform:scaleY(.5);transform-origin:top;clip-path:inset(80px 0 0)}",
    ).replace(
        "<span>Menu",
        "<svg aria-hidden=true><rect width='100%' height='100%' fill='#fff'/></svg><span>Menu",
    ),
    "svg-view-box-clip": bar_page(
        820,
        height=920,
        style=".bar svg{position:absolute;top:-48px;inset-inline:0;width:100%;height:48px}.bar rect{clip-path:inset(24px 0 0) view-box}",
    ).replace(
        "<span>Menu",
        "<svg aria-hidden=true><rect y='24' width='100%' height='24' fill='#fff'/></svg><span>Menu",
    ),
    "scaled-svg-group-clip": bar_page(
        820,
        height=930,
        style=".bar svg{position:absolute;top:-84px;inset-inline:0;width:100%;height:168px}.bar g{transform:scaleY(.5);clip-path:inset(80px 0 0) fill-box}.bar span{position:relative;z-index:1}",
    ).replace(
        "<span>Menu",
        "<svg aria-hidden=true><g><rect width='100%' height='100%' fill='#fff'/></g></svg><span>Menu",
    ),
    "overflowing-svg": bar_page(
        856,
        height=950,
        style=".bar svg{position:absolute;top:0;inset-inline:0;width:100%;height:60px;overflow:visible}.bar span{position:relative;z-index:1}",
    ).replace(
        "<span>Menu",
        "<svg aria-hidden=true><rect y='-36' width='100%' height='36' fill='#fff'/></svg><span>Menu",
    ),
    "sticky-in-fixed-drawer": bar_page(
        856,
        height=880,
        position="sticky",
        style=RAISED_PAINT
        + ".drawer{position:fixed;inset:0;overflow:auto}.drawer aside{height:60px}",
    )
    .replace("<main>", "<div class=drawer><main>")
    .replace("</nav>", "</nav><aside></aside></div>"),
    "sticky-with-suggestions-scrolling-in-the-pane": bar_page(
        356,
        position="sticky",
        nested=True,
        style=".list{transform:translateZ(0)}.bar span{visibility:hidden}.bar .suggestions{position:fixed;inset:340px 0 auto;height:60px;background:#fff}",
    ).replace("<span>Menu", "<div class=suggestions></div><span>Menu"),
    "sticky-in-moving-clip": bar_page(
        861,
        height=900,
        position="sticky",
        style=RAISED_PAINT + ".host{min-height:960px;clip-path:inset(850px 0 0)}",
    )
    .replace("<main>", "<div class=host><main>")
    .replace("</nav>", "</nav></div>"),
    "sticky-in-moving-overflow-clip": bar_page(
        856,
        height=900,
        position="sticky",
        style=RAISED_PAINT
        + "main{position:absolute;inset:0 0 auto}.host{height:120px;margin-top:830px;overflow:clip}.content{height:180px}.lead{height:100px}",
    )
    .replace(
        "</main>", "</main><div class=host><div class=content><div class=lead></div>"
    )
    .replace("</nav>", "</nav></div></div>"),
    "raised-clip-margin": bar_page(
        856,
        height=940,
        style=RAISED_PAINT
        + ".bar{overflow:clip;overflow-clip-margin:content-box 24px}",
    ),
    "rotated-paint-only": bar_page(
        856,
        height=900,
        style=RAISED_PAINT
        + ".bar{background:none}.bar::before{top:0;height:60px;rotate:1deg}",
    ),
    "grid-paint-only": bar_page(
        856,
        height=900,
        style='.bar{background:none;grid-template:1fr / 1fr}.bar::before,.bar span{grid-area:1 / 1}.bar span{position:relative;z-index:1}.bar::before{content:"";place-self:stretch;position:relative;z-index:0;background:#fff}',
    ),
    "full-width-status": bar_page(856).replace(
        "<nav class=bar>", '<nav class=bar role="status">'
    ),
    "transparent-link-paint": bar_page(
        856,
        height=900,
        style=".bar{background:none}.bar a{position:absolute;top:18px;left:0;color:#111}.bar a:last-child{left:auto;right:0}",
    ).replace(
        "<span>Menu</span>", "<a href=#orders>Checkout</a><a href=#help>Help</a>"
    ),
    "transparent-control-label": bar_page(
        856,
        height=900,
        style=".bar{background:none}.bar button{width:100%;height:60px;text-align:left;background:none;border:0;color:#111}",
    ).replace("<span>Menu</span>", "<button>Checkout</button>"),
    "control-with-clipped-help": bar_page(
        856,
        style=".bar{background:none}.bar button{width:100%;height:60px;background:#fff}.bar a{position:absolute;clip-path:inset(100%)}",
    ).replace("<span>Menu</span>", "<button>Checkout</button><a href=#help>Help</a>"),
    "control-with-offscreen-help": bar_page(
        856,
        style=".bar{background:none}.bar button{width:100%;height:60px;background:#fff}.bar a{position:absolute;translate:0 100px}",
    ).replace("<span>Menu</span>", "<button>Checkout</button><a href=#help>Help</a>"),
    "trailing-block-paint": bar_page(
        856,
        height=900,
        style=TRAILING_STRIP,
    ),
    "control-with-ancestor-clipped-help": bar_page(
        856,
        style=".bar{background:none}.bar button{width:100%;height:60px;background:#fff}.bar a{position:absolute;top:-60px}.host{position:absolute;inset:0;clip-path:inset(840px 0 0)}",
    ).replace(
        "<nav class=bar><span>Menu</span></nav>",
        "<div class=host><nav class=bar><button>Checkout</button><a href=#help>Help</a></nav></div>",
    ),
    "control-with-legacy-clipped-help": bar_page(
        856,
        style=".bar{background:none}.bar button{width:100%;height:60px;background:#fff}.bar a{position:absolute;clip:rect(0,0,0,0)}",
    ).replace("<span>Menu</span>", "<button>Checkout</button><a href=#help>Help</a>"),
    "generated-image-paint": bar_page(
        856,
        height=950,
        style='.bar::before{content:url("data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7");position:absolute;top:-24px;left:0;width:80px;height:24px}',
    ),
    "centred-generated-label": bar_page(
        856,
        height=900,
        style='p{text-align:center}.bar{display:block;background:none;text-align:center;padding-top:18px}.bar::before{content:"Menu";display:block}.bar span{display:none}',
    ),
    "generated-divider": bar_page(
        856,
        height=900,
        style='.bar{display:block;background:none}.bar::before{content:"";display:block;width:100%;height:40px;background:#111}.bar span{display:none}',
    ),
    "inert-label-paint": bar_page(
        856,
        height=900,
        style=".bar{background:none}.bar span{position:absolute;top:18px;left:0}",
    ).replace("<span>Menu</span>", "<span inert>Checkout</span>"),
    "raised-label": bar_page(
        856,
        height=950,
        style='.bar::before{content:"Badge";position:absolute;left:0;top:-24px;width:80px;height:24px;color:#111}',
    ),
    "translated-label": bar_page(
        856,
        height=950,
        style='.bar{display:block}.bar::before{content:"Badge";display:block;translate:0 -24px;width:80px;height:24px;color:#111}',
    ),
    "click-through-status": bar_page(
        856,
        style=".notice{position:absolute;inset:0;background:#222;color:#fff;pointer-events:none}",
    ).replace("<span>Menu</span>", '<span role="status" class="notice">Saved</span>'),
    "opaque-wrapper-sole-button": bar_page(
        856, style=".bar button{width:100%;height:60px;background:#fff}"
    ).replace("<span>Menu</span>", "<button>Checkout</button>"),
    "transparent-sole-button": bar_page(
        856, style=".bar button{width:100%;height:60px;background:transparent;border:0}"
    ).replace("<span>Menu</span>", "<button>Checkout</button>"),
    "shield-over-sole-button": bar_page(
        856,
        style=".bar{background:none}.bar button{width:100%;height:60px;background:#fff}.bar span{position:absolute;inset:0}",
    ).replace("<span>Menu</span>", "<button>Checkout</button><span>Loading</span>"),
    "boxless-paint-host": bar_page(
        856,
        height=940,
        style='.bar span{display:contents}.bar span::before{content:"";position:absolute;top:-24px;height:24px;inset-inline:0;background:#fff;pointer-events:none}',
    ),
    "boxless-text-host": bar_page(
        856,
        style='.copy{display:contents}.copy::after{content:"More";position:fixed;top:880px;left:0;width:80px;height:18px}',
    ).replace("activity</p>", "activity<span class=copy></span></p>"),
    "counter-under-bar": bar_page(
        856,
        style="p{counter-reset:row 1}p::after{content:counter(row);position:fixed;top:880px;left:0;width:80px;height:18px}",
    ),
    "detached-click-through-toast": bar_page(
        806,
        style=".bar{height:100px;background:none}.bar span,.toolbar{position:absolute;inset-inline:0;background:#fff}.bar span{top:5px;height:24px;pointer-events:none}.toolbar{bottom:0;height:50px}",
    ).replace("<span>Menu", "<div class=toolbar></div><span>Saved"),
    "detached-toast-at-line-edge": bar_page(
        823,
        height=900,
        style=".bar{height:100px;background:none}.bar span,.toolbar{position:absolute;inset-inline:0;background:#fff}.bar span{top:5px;height:24px;pointer-events:none}.toolbar{bottom:0;height:50px}",
    ).replace("<span>Menu", "<div class=toolbar></div><span>Saved"),
    "detached-toast-over-one-control": bar_page(
        806,
        style=".bar{height:100px;background:none}.bar span{position:absolute;inset-inline:0;top:5px;height:24px;background:#fff;pointer-events:none}.bar button{position:absolute;right:0;bottom:0;width:160px;height:50px;background:#fff}",
    ).replace("<span>Menu</span>", "<span>Saved</span><button>Checkout</button>"),
    "margin-before-trailing-text": bar_page(
        856,
        position="sticky",
        style=RAISED_PAINT
        + ".bar::before{top:-56px;height:56px}body{min-height:1000px}main{height:auto}p{margin-bottom:24px}",
    ).replace("</main>", "More</main>"),
}


RAISED_PAINT_CASES = {
    "behind-label": True,
    "outside-bar": True,
    "click-through": True,
    "svg": True,
    "svg-sides": False,
    "svg-left": True,
    "svg-clipped": False,
    "svg-group": False,
    "svg-use": False,
    "svg-use-centre": True,
    "svg-use-centre-unfilled": False,
    "svg-use-centre-styled": True,
    "svg-stroke-clipped": False,
    "svg-use-centre-clipped": False,
    "svg-use-centre-inherited": False,
}


def svg_paint_page(paint: str) -> str:
    rectangles = (
        "<rect width=1280 height=24 fill='#fff'/>"
        if paint in ("svg", "svg-clipped")
        else "<rect width=128 height=24 fill='#fff'/><rect x=1152 width=128 height=24 fill='#fff'/>"
    )
    if paint == "svg-group":
        rectangles = f'<g>{rectangles}<path fill="none" d="M0 0L1280 24Z"/><path fill="#fff" d="M0 0H128V24Z"/></g>'
    if paint.startswith("svg-use"):
        x = 576 if paint.startswith("svg-use-centre") else 0
        fill = "none" if paint.endswith("-unfilled") else "#fff"
        rectangles = f'<defs><rect id="mark" width="128" height="24" fill="{fill}"/></defs><use href="#mark" x="{x}"/>'
    if paint == "svg-use-centre-styled":
        rectangles = '<defs><rect id="mark" width="128" height="24"/></defs><use href="#mark" x="576" fill="none"/>'
    if paint == "svg-use-centre-inherited":
        rectangles = '<defs><rect class="mark" id="mark" width="128" height="24" fill="#fff"/></defs><use href="#mark" x="576" fill="none"/>'
    if paint == "svg-stroke-clipped":
        rectangles = '<rect width="1280" height="24" fill="none" stroke="#fff" stroke-width="6"/>'
    return bar_page(
        856,
        height=940,
        style=".bar svg{position:absolute;top:-24px;inset-inline:0;width:100%;height:24px}"
        + (
            "p{text-align:center}"
            if paint in ("svg-sides", "svg-group") or paint.startswith("svg-use")
            else ""
        )
        + ("svg rect{clip-path:inset(100% 0 0)}" if paint.endswith("-clipped") else "")
        + ("svg, #mark{fill:#fff}" if paint == "svg-use-centre-styled" else "")
        + (
            "svg{fill:#fff}#mark{fill:inherit}.mark{fill:#fff}"
            if paint == "svg-use-centre-inherited"
            else ""
        ),
    ).replace(
        "<span>Menu",
        f"<svg aria-hidden=true viewBox='0 0 1280 24'>{rectangles}</svg><span>Menu",
    )


def raised_paint_page(paint: str) -> str:
    if paint == "outside-bar":
        return bar_page(
            820,
            height=900,
            style='.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}',
        )
    if paint.startswith("svg"):
        return svg_paint_page(paint)
    events = "none" if paint == "click-through" else "auto"
    return bar_page(
        856,
        height=940,
        style=f".paint{{position:absolute;top:-24px;inset-inline:0;height:84px;background:#fff;pointer-events:{events}}}.bar span{{position:relative}}",
    ).replace("<span>Menu", "<div class=paint></div><span>Menu")


def inset_toolbar_under_footer() -> str:
    return bar_page(
        856,
        style=".bar{bottom:12px;background:transparent;backdrop-filter:blur(4px)}"
        ".footer{position:fixed;inset:auto 0 0;height:60px;background:#eee;z-index:2}",
    ).replace("</nav>", '</nav><nav class=footer aria-label="Footer"></nav>')


def generated_clear_page(style: str) -> str:
    page = bar_page(856, height=940, style=style)
    if ".bar.direct" in style:
        if "input.bar.direct" in style:
            return page.replace(
                "<nav class=bar><span>Menu</span></nav>",
                "<input class='bar direct' type=submit value=Checkout>",
            )
        if ".bar button" in style:
            return page.replace("<span>Menu</span>", "<button>Checkout</button>")
        return page.replace(
            "<nav class=bar><span>Menu</span></nav>",
            "<button class='bar direct'>Checkout</button>",
        )
    if ".bar button{" in style:
        return page.replace("<span>Menu</span>", "<button>Checkout</button>")
    if ".bar span{display:none}" in style:
        return page.replace(
            "</nav>", "<button style='justify-self:end'>Help</button></nav>"
        )
    if "[role=status]" in style:
        return page.replace("<span>Menu", '<span role="status">Menu')
    return page


def line_clearance_page(long: bool) -> str:
    if long:
        return bar_page(356, height=1500).replace(
            "Recent activity", "<br>".join(["Recent activity"] * 42)
        )
    css = '.bar::before{content:"";position:absolute;inset:-16px 0 auto 128px;height:16px;background:#fff}'
    return bar_page(844, height=956, style=css).replace(
        "Recent activity", "Recent activity and earlier messages<br>Short"
    )


def chat(
    *,
    stacked: bool = False,
    labels: int = 0,
    before: int = 6,
    after: int = 6,
    style: str = "",
    top_picture: bool = False,
    toast: bool = False,
    chart: bool = False,
) -> str:
    """The chat screen: `before` notes, the picture with its two buttons, then `after` notes; `stacked` puts the header actions under the title, `labels` adds that many labelled fields to the composer, `style` adds CSS, `top_picture` adds a second picture first, `toast` adds a fixed bar at the bottom and `chart` draws the picture as an inline chart."""
    rows = PICTURE if top_picture else ""
    rows += "".join(ROW.format(n=n) for n in range(1, before + 1))
    rows += CHART if chart else PICTURE
    rows += "".join(ROW.format(n=n) for n in range(before + 1, before + after + 1))
    fields = "".join(
        f"<label for=f{n}>Field {n}</label><input id=f{n}>"
        for n in range(1, labels + 1)
    )
    top = "top stacked" if stacked else "top"
    return (
        "<!doctype html><html lang=en><head><meta charset=utf-8><title>Chat</title>"
        f"<style>{CSS}{TOAST_CSS if toast else ''}{style}</style></head><body><div class=app>"
        "<nav aria-label=Rooms><a href=#a>Inbox</a><a href=#b>Archive</a></nav>"
        f"<main><header class='{top}'><h1>Chat</h1><div class=acts>"
        "<button type=button>Export</button><button type=button>Close</button></div></header>"
        f"<ol class=list aria-label=Messages>{rows}</ol>"
        f"<form class=composer>{fields}<label for=m>Message</label><textarea id=m></textarea>"
        f"<button type=submit>Send</button></form></main></div>{TOAST if toast else ''}</body></html>"
    )
