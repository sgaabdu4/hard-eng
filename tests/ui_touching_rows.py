"""Pages of the touching blocks test: each has a body, a style and the count of its findings."""

from test_ui_faults_browser import PICTURE

TABLE = (
    "<table><thead><tr><th>Name</th></tr></thead>"
    "<tbody><tr><td>Ada</td></tr><tr><td>Bo</td></tr></tbody>"
    "<tfoot><tr><td>Two</td></tr></tfoot></table>"
)
TABLE_CSS = "table{border-collapse:collapse;width:100%}th{background:#eee}td{border:1px solid #ccc}"
# The fields draw no side; `.pad` puts space between their box and their text.
PLAIN = ".k{appearance:none;background:transparent;border:0;margin:0}.pad{padding:12px 16px}"
STRIPES = (
    TABLE_CSS + "tr.odd,.sel{background:#eee}tr.even{background:#ddd}"
    "caption{background:#eee}"
)
FILLED_DIVS = "<div class=fill>Name</div><div class='fill r'>Ada</div>"


def table(*rows: str) -> str:
    return f"<table><tbody>{''.join(rows)}</tbody></table>"


def over(field: str) -> str:
    return f"{field}<div class=fill>Plan</div>"


def stacked(field: str) -> str:
    return f"<div class=card>{field}{field}</div>"


def under(field: str) -> str:
    return f"<div class=fill>Plan</div>{field}"


def rows_1() -> dict[str, tuple[str, str, int]]:
    return {
        "table-sections": (TABLE, TABLE_CSS, 0),
        "a-table-under-a-filled-block": (under(TABLE), TABLE_CSS, 1),
        "two-touching-blocks-that-are-no-table-sections": (
            "<div class=fill>Name</div><div class='fill r'>Ada</div>",
            "",
            1,
        ),
        "value-buttons": (stacked("<input type=button class='g r' value=Go>"), "", 0),
        "text-fields": (stacked("<input class='g r' value=Ada>"), "", 0),
        "selects": (
            stacked("<select class='g r k'><option>Ada</option></select>"),
            "",
            0,
        ),
        "text-areas": (stacked("<textarea class='g r k pad'>Ada</textarea>"), "", 0),
        "filled-value-buttons": (
            stacked("<input type=button class='g r' value=Go>"),
            ".g{background:#eee}",
            1,
        ),
    }


def rows_2() -> dict[str, tuple[str, str, int]]:
    return {
        "a-field-with-text-on-its-edge": (
            under("<input class='k t' value=Ada>"),
            ".t{display:block;padding:0}",
            1,
        ),
        "a-tall-field-with-centred-text": (
            under("<input class='k tall' value=Ada>"),
            ".tall{display:block;padding:0;height:60px}",
            0,
        ),
        "a-file-input-with-inner-padding": (
            under("<input type=file class='k pad'>"),
            "",
            0,
        ),
        "a-tall-file-input": (
            under("<input type=file class='k t'>"),
            ".t{display:block;padding:0;height:60px}",
            1,
        ),
        "an-image-input-with-inner-padding": (
            under(f'<input type=image class="k pad" alt=Go src="{PICTURE}">'),
            ".pad{display:block}",
            1,
        ),
        "a-field-whose-line-fills-it": (
            under("<input class='k line' value=Ada>"),
            ".line{display:block;padding:0;height:44px;line-height:44px}",
            0,
        ),
        "tall-text-areas": (
            stacked("<textarea class='g k'>Ada</textarea>"),
            ".g{display:block;height:100px;padding:0}",
            0,
        ),
        "a-tall-text-area-over-a-filled-block": (
            over("<textarea class='k t'>Ada</textarea>"),
            ".t{display:block;padding:0;height:100px}",
            0,
        ),
    }


def rows_3() -> dict[str, tuple[str, str, int]]:
    return {
        "a-text-area-filled-by-its-lines": (
            over("<textarea class='k t'>Ada&#10;Bo</textarea>"),
            ".t{display:block;padding:0;line-height:20px;height:40px}",
            1,
        ),
        "a-text-area-filled-by-wrapped-text": (
            over(f"<textarea class='k t'>{'plan ' * 30}</textarea>"),
            ".t{display:block;padding:0;line-height:20px;height:40px;width:100px}",
            1,
        ),
        "a-tall-file-input-over-a-filled-block": (
            over("<input type=file class='k t'>"),
            ".t{display:block;padding:0;height:100px}",
            0,
        ),
        "a-file-input-over-a-filled-block": (
            over("<input type=file class='k t'>"),
            ".t{display:block;padding:0}",
            1,
        ),
        "striped-rows": (
            table("<tr class=odd><td>Ada</td></tr>", "<tr class=even><td>Bo</td></tr>"),
            STRIPES,
            0,
        ),
        "a-header-row-in-the-body": (
            table("<tr class=odd><th>Name</th></tr>", "<tr><td>Bo</td></tr>"),
            STRIPES,
            0,
        ),
        "a-selected-row": (
            table("<tr><td>Ada</td></tr>", "<tr class=sel><td>Bo</td></tr>"),
            STRIPES,
            0,
        ),
        "a-caption-above-the-head": (
            "<table><caption>Team</caption><thead><tr><th>Name</th></tr></thead></table>",
            STRIPES,
            0,
        ),
    }


def rows_4() -> dict[str, tuple[str, str, int]]:
    return {
        "row-groups-of-a-table-role": (
            (
                "<div role=table><div role=rowgroup class=fill>Name</div>"
                "<div role=rowgroup class='fill r'>Ada</div></div>"
            ),
            "",
            0,
        ),
        "rows-of-a-grid-role": (
            (
                "<div role=grid><div role=row class=fill>Name</div>"
                "<div role=row class='fill r'>Ada</div></div>"
            ),
            "",
            0,
        ),
        "rows-with-no-table": (
            "<div role=row class=fill>Name</div><div role=row class='fill r'>Ada</div>",
            "",
            1,
        ),
        "two-tables-that-touch": (
            table("<tr class=odd><td>Ada</td></tr>")
            + table("<tr class=odd><td>Bo</td></tr>").replace(
                "<table>", "<table class=two>"
            ),
            STRIPES,
            1,
        ),
        "two-blocks-in-one-cell": (table(f"<tr><td>{FILLED_DIVS}</td></tr>"), "", 1),
        "buttons-with-a-label-element": (
            stacked("<button class='k r'><span>Go</span></button>"),
            ".k{display:block;padding:12px 16px}",
            0,
        ),
        "flex-buttons-with-a-label-element": (
            stacked("<button class='k r'><span>Go</span></button>"),
            ".k{display:flex;padding:12px 16px}",
            0,
        ),
        "a-label-element-on-the-button-edge": (
            under("<button class='k t'><span>Go</span></button>"),
            ".t{display:block;padding:0}",
            1,
        ),
        "a-drawn-label-element": (
            under("<button class=k><span class=chip>Go</span></button>"),
            ".k{display:block;padding:0;line-height:1}.chip{background:#eee}",
            1,
        ),
    }


ROWS = rows_1() | rows_2() | rows_3() | rows_4()
ICON = "<svg width=16 height=16 viewBox='0 0 16 16'><rect width=16 height=16 /></svg>"
# Undrawn buttons with room between their box and what they paint.
ROOMY = ".k{display:block;padding:12px 16px}"
INSIDE = {
    "an-svg-icon-and-a-span": f"{ICON}<span>Go</span>",
    "an-inline-block-icon": "<i class=ic></i> Go",
    "an-inline-block-label": "<span class=ib>Go</span>",
    "a-screen-reader-span": "<span class=sr>Open</span>Go",
    "a-hidden-span": "Go<span hidden>Open</span>",
    "an-arrow-after": "<span class=more>Go</span>",
    "a-block-label": "<span class=bl>Go</span>",
}
INSIDE_CSS = (
    ".ic{display:inline-block;width:16px;height:16px;background:#333}.ib{display:inline-block}"
    ".sr{position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0)}"
    ".more::after{content:' >'}.bl{display:block}svg{vertical-align:middle}"
)
for name, inside in INSIDE.items():
    ROWS[name] = (
        stacked(f"<button class='k r'>{inside}</button>"),
        ROOMY + INSIDE_CSS,
        0,
    )
    # The same button with no padding paints on its edge.
    ROWS[f"{name}-on-the-edge"] = (
        under(f"<button class=k>{inside}</button>"),
        ".k{display:block;padding:0;line-height:1}" + INSIDE_CSS,
        1,
    )
CLAMPED = (
    ROOMY
    + ".cut{width:200px;line-height:20px}.cut span{display:block;height:20px;overflow:hidden}"
)
ROWS |= {
    "an-arrow-after-the-button": (
        stacked("<button class='k r more'>Go</button>"),
        ROOMY + INSIDE_CSS,
        0,
    ),
    "a-button-with-a-line-drawn-on-its-edge": (
        under("<button class='k bar'>Go</button>"),
        ROOMY
        + ".bar{position:relative}.bar::after{content:'';position:absolute;top:0;left:0;right:0;height:2px;background:#333}",
        1,
    ),
    "an-empty-field": (under("<input class='k t'>"), ".t{display:block;padding:0}", 0),
    "an-empty-field-with-a-placeholder": (
        under("<input class='k t' placeholder=Name>"),
        ".t{display:block;padding:0}",
        1,
    ),
    "clamped-text-in-a-roomy-link": (
        over(f"<a href=/x class='k cut'><span>{'plan ' * 60}</span></a>"),
        CLAMPED,
        0,
    ),
    "clamped-text-on-the-link-edge": (
        over(f"<a href=/x class='k cut'><span>{'plan ' * 60}</span></a>"),
        CLAMPED + ".k{padding:0}",
        1,
    ),
    "a-cropped-image-in-a-roomy-link": (
        over(
            "<a href=/x class='k crop'><span><svg width=40 height=90><rect width=40 height=90 /></svg></span></a>"
        ),
        ROOMY + ".crop span{display:block;height:20px;overflow:hidden}",
        0,
    ),
}
