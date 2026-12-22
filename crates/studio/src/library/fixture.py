import json

__version__ = "9.9.9"

FAMILIES = {
    "bar": {
        "default": "basic",
        "kind": "2d",
        "variants": [{"key": "basic", "aliases": []}, {"key": "horizontal", "aliases": ["h"]}],
    },
    "orbit": {"default": "basic", "kind": "2d", "variants": [{"key": "basic", "aliases": []}]},
}

DEMOS = {
    "bar": 'labels=["A","B","C"], values=[3,5,2]',
    "orbit": 'labels=["A","B"], values=[1,2], ring=[0.5,0.9]',
}

REQUIRED = {"bar": ["labels", "values"], "orbit": ["labels", "values", "ring"]}


def _chart_variants_json():
    return json.dumps(FAMILIES)


def demo(chart, variant=None):
    chosen = "" if variant in (None, FAMILIES[chart]["default"]) else ',\n    variant="%s"' % variant
    return 'import seraplot as sp\n\nc = sp.%s(\n    "Demo",\n    %s%s\n)\n' % (chart, DEMOS[chart], chosen)


def _true_required_params_json(chart=None, variant=None):
    return json.dumps(REQUIRED.get(chart, []) if chart else {})


def _docs_json():
    return json.dumps(
        [
            {
                "name": "highlight",
                "category": "chart_method",
                "en": "Highlights one mark.",
                "params": [{"name": "index", "ty": "int", "en": "Mark to highlight."}],
                "aliases": [],
            }
        ]
    )


def _chart_methods_json():
    return json.dumps(["highlight"])


def _map_regions_json():
    return json.dumps({"default": "world", "regions": [{"key": "world", "display_name": "World"}]})


class Chart:
    def __init__(self, html):
        self.html = html

    def highlight(self, index, color=None):
        return Chart(self.html.replace("</svg>", '<g data-highlight="%s"></g></svg>' % index))

    highlight.__text_signature__ = "($self, /, index, color=None)"


def _sera_call(name, payload):
    kwargs = json.loads(payload)
    if name not in FAMILIES:
        raise ValueError("unknown chart %s" % name)
    return '<svg data-family="%s" data-points="%d"></svg>' % (name, len(kwargs.get("values") or []))
