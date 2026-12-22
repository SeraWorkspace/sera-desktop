# Notebooks

[Feature guide](../FEATURES.md) › Notebooks

Sera Desktop opens, edits and runs Jupyter notebooks with your own Python. The file stays a standard `.ipynb` (nbformat 4), so it opens unchanged in Jupyter, VS Code or GitHub. On top of that, the runner knows which cells depend on which, so outputs never silently go stale.

![A Jupyter notebook open in Sera Desktop: a Markdown heading, three code cells with their execution counts, printed output, a dictionary result and an HTML output, and a new cell run with Shift+Enter](../screenshots/features/21-notebook.png)

## What you can do

- Open a `.ipynb` like any file, or create one with *File › New notebook…*.
- Edit code and Markdown cells, run one, some or all of them, and see rich outputs: text, tables, SeraPlot charts, images and matplotlib figures.
- Re-run the cells that depend on the one you changed, and see which outputs are stale.
- Interrupt a running cell without losing your variables.
- Choose the Python that runs the notebook, install packages into it, and inspect every variable.
- Open the SeraPlot chart of a cell in the studio, edit it visually and [write it back into the cell](export.md#chart-to-code-and-back).

## How to

### Run cells

| To | Do |
| --- | --- |
| Run a cell and move to the next | <kbd>Shift</kbd> <kbd>Enter</kbd>, which adds a cell at the end if needed |
| Run a cell and stay | <kbd>Ctrl</kbd> <kbd>Enter</kbd> |
| Run every cell in order | **Run all** (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Enter</kbd>), which stops at the first error |
| Run some cells | <kbd>Shift</kbd>- or <kbd>Ctrl</kbd>-click them, then **Run selected** |

### Edit cells

Code cells edit in place, with <kbd>Tab</kbd> to indent. Markdown cells show rendered; double-click one, or press <kbd>Enter</kbd> on it, to edit it again. Add, delete, move and duplicate cells with the buttons beside the selected cell or from the *Notebook* menu, and switch a cell between code and Markdown.

### Read outputs

Outputs show under each cell: printed text, warnings, the value of the last line, `display()` calls, HTML (SeraPlot charts and pandas tables), SVG, PNG and matplotlib figures, Markdown, and errors with a traceback that starts in your cell. Every edit and every run is written back to the same `.ipynb` a moment later, outputs included.

### Smart execution

![A notebook after a cell was changed with re-running turned off: the two cells that read the changed variable carry a "Stale: totals" flag, and every cell shows its run time and memory change](../screenshots/features/22-notebook-execution.png)

- **Run state**: the gutter shows `[*]` with a pulse while a cell runs, `[…]` for cells waiting their turn in *Run all*, and a red edge on a cell whose last run failed.
- **Run time and memory**: under each cell, how long its last run took, how much the kernel's memory grew or shrank, and the kernel's total memory.
- **Interrupt** (header button, the stop button on a running cell, or *Notebook › Interrupt running cell*) stops the cell and keeps every variable. Code stuck in a call that cannot be interrupted gets three seconds; then the kernel restarts and you are told its variables are cleared.
- **Re-run dependents**: Sera Desktop notes which variables each cell reads and sets. After you run a cell, the cells below it that read what it changed run again, in order, down the chain. Only cells that have already run are re-run. Turn it off with the *Re-run dependents* box; the choice is saved in the notebook.
- **Stale cells**: a cell that read a variable another cell has changed since is flagged *Stale* with the variable names.

### Choose the Python and install packages

![The Notebook kernel dialog listing the Python installs found on the computer, a virtual environment, a Jupyter kernel, Conda environments and the system Python, each with its version, above an Install packages field showing pip's output](../screenshots/features/23-notebook-kernel.png)

Click the kernel status in the notebook header, or *Notebook › Choose Python…*. Sera Desktop lists, each with its version:

- the virtual environments beside the notebook and in its parent folders (`.venv`, `venv`, `env`);
- the active virtual or Conda environment, Conda installs and their environments;
- Jupyter kernels whose language is Python;
- the Pythons on your `PATH`.

Pick one, or type or browse to any other `python` executable. The choice is remembered for that notebook on this computer, never written into the `.ipynb`, and switching restarts the kernel.

**Install packages** (*Notebook › Install packages…*) takes names with optional versions, such as `pandas scikit-learn==1.5`, and shows pip's output. When a cell fails with `ModuleNotFoundError`, an *Install* button appears under the error with the usual package name (`sklearn` installs `scikit-learn`, `cv2` installs `opencv-python`).

### Inspect variables

![The variable inspector open under the notebook header, listing each variable with its type, shape, size in memory and a preview of its value](../screenshots/features/24-notebook-variables.png)

**Variables** in the header opens the variable inspector: every variable the kernel holds, with its type, shape (rows × columns for data frames and arrays, length for lists and dicts), size in memory and a preview. It refreshes after each run; modules, functions and classes are left out.

## Good to know

The cells run in one Python process per notebook, started on the first run in the notebook's folder. Variables live as long as that process, and *Restart kernel* (header, kernel dialog or *Notebook* menu) clears them. Only the computer that opens the notebook runs it.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Run cell and move on | <kbd>Shift</kbd> <kbd>Enter</kbd> |
| Run cell and stay | <kbd>Ctrl</kbd> <kbd>Enter</kbd> |
| Run all cells | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Enter</kbd> |
| Edit a Markdown cell | <kbd>Enter</kbd> or double-click |
| Indent | <kbd>Tab</kbd> |

Every *Notebook* menu command can get its own key in [Keyboard shortcuts](shortcuts.md).

## See also

- [Python](python.md) to run a single script against the open table
- [Chart to code and back](export.md#chart-to-code-and-back)
