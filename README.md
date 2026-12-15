# CraftShelf

CraftShelf is a free Windows desktop utility that turns saved CadCraft library items into folders you can import in BIMCraft. It converts 3D geometry to GLB and supported 2D drawings to DXF. Each folder holds up to 180 files, so you can load a category in manageable batches.

## Why I built it

I'm Austin, a welder and fabricator. While designing my home, I wanted to use library objects in the desktop edition of BIMCraft. I could import a folder of models, but the items I had were in a different format. CraftShelf grew out of that problem.

People on GitHub have shared tools and knowledge that helped me learn and build things on my own. This is my way of giving something back. If it saves you a few hours, it’s done its job.

I developed CraftShelf with AI assistance. Feedback from people using it on real projects is welcome.

## Use your saved library

1. On Windows x64, extract the Windows release to a writable folder and open **CraftShelf.exe**, or build from source below. The executable is unsigned. You need a working OpenGL driver.
2. Click **Library folder** and select the folder containing your saved `item.json` files. CraftShelf searches subfolders automatically.
3. Choose **Convert saved items**. This works offline. The original files stay in place.
4. Click **Open output**. Inside a category, find a folder such as `Batch-0001`.
5. In BIMCraft, select **Library → Files… → Choose a folder…** and pick that batch. Leave units as specified by the file and use Y up for GLB.

If a part is missing, check the report in `BIMCraft-Ready`. You can rerun a batch after stopping. CraftShelf skips matching filenames already present. Older versions can remain alongside newer ones.

## Online catalog (experimental)

**Load online catalog** requests public listings from CadCraft. Search by category, check the groups you need, then click **Download + convert**. Select visible adds matching categories to your existing selection. Check the selected count before starting. Pause and Stop take effect between items or retries.

Start with a small category. Use this feature only where allowed by the service and the item licenses. Bulk access permissions have not been confirmed. If the server rate-limits you, stop and wait before retrying. No account credentials are required.

## Limitations and credits

Exports are static. Parametric editing, textures, text, styling and some drawing details may be lost. Rules, add-ons and items without supported geometry may be skipped. Verify dimensions before fabrication.

CraftShelf is an independent project, unaffiliated with CadCraft or BIMCraft. The [MIT license](LICENSE) covers CraftShelf's own code. Third-party dependencies and downloaded models retain their own licenses. Keep the original item metadata and credits when required. No model library is included.

## Build and test on Windows

Install stable Rust for Windows x64 MSVC and the Visual Studio C++ build tools with the Windows SDK. From the repository root run

```powershell
cargo test --locked --release
cargo build --locked --release
```

The application is written to `target/release/CraftShelf.exe`. Standard tests run offline after dependencies are installed. The optional live test contacts CadCraft and downloads one item.

## Contributing

Issues and pull requests are welcome. For an import problem, include Windows and BIMCraft versions, the file type, steps to reproduce and what you expected. Remove personal paths and private model data. Share example files only if you have permission.
