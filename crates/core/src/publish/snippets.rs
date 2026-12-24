use super::Snippet;

const FRAME: &str = concat!(
    "<iframe src=\"{{page}}\" title=\"{{title}}\" ",
    "width=\"{{width}}\" height=\"{{height}}\" ",
    "loading=\"lazy\" style=\"border:0\"></iframe>",
);

const IMAGE: &str = "[![{{title}}]({{image}})]({{page}})";

const LINK: &str = "[{{title}}]({{page}})";

const NOTEBOOK: &str = concat!(
    "from IPython.display import IFrame\n",
    "\n",
    "IFrame(\"{{page}}\", width={{width}}, height={{height}})",
);

inventory::submit! { Snippet("html", "HTML", 0, FRAME, FRAME) }
inventory::submit! { Snippet("markdown", "Markdown", 1, IMAGE, LINK) }
inventory::submit! { Snippet("notebook", "Notebook", 2, NOTEBOOK, NOTEBOOK) }
