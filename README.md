# Convert Apple Journals To Obsidian

## Description

This project allows you to export your journals from [Apple Journal](https://apps.apple.com/ca/app/journal/id6447391597) to Obsidian Markdown files.

## Installation and Usage

To install the project, you need to [clone this repository](https://docs.github.com/en/repositories/creating-and-managing-repositories/cloning-a-repository) to your local machine. 

## Dependencies

In order to run the project, you will need the following dependencies installed on your machine:

1. LibHeif ([Github](https://github.com/strukturag/libheif)) ([brew installation](https://formulae.brew.sh/formula/libheif))
2. Darktable ([installation](https://www.darktable.org/install/))
3. SIPS (Scriptable Image Processing System) (pre-installed on MacOS)

You will also need a rust compiler to actually run the program ([installation](https://rust-lang.org/tools/install/)).

### Obsidian Dependencies

The output of this project assumes you have the following obsidian extensions installed (though they are by no means necessary):

- Calendar ([link](https://community.obsidian.md/plugins/calendar))
- Folder Notes ([link](https://community.obsidian.md/plugins/folder-notes))
- Image Gallery ([link](https://community.obsidian.md/plugins/obsidian-image-gallery))

None of these are required, and substitutes should work perfectly fine.

## Usage

To use the program, first export your Apple Journals. 

To do this, go `file -> export` or press `cmd + shift + E`. Make the output directory the root directory for this project (`convertAppleJournalsToObsidian`). 

Once you have exported your entries, run the rust program using the following command:

```rust
cargo run --release
```

Once completed, you will find an output directory has been created. Simply add its contents to your obsidian vault.

## Output structure

The structure of `output` will look like the following:

```
output
├── 2026-11-30 # this is the date of the journal
│   ├── 2026-11-30.md
│   ├── 69b163b0-e829-41cb-8dc1-831f9f06c38e.jpeg # these are your photos
│   ├── 644e4823-c967-4cc6-b61b-79adcd6a4cfc.jpeg
│   └── ...
├── 2026-11-29
│   ├── 2026-11-29.md
│   └── ...
├── 2026-11-28
│   ├── 2026-11-28.md
│   └── ...
└── ...
```

Each journal entry will get it's own directory, named after the date of the journal. Inside each directory will be the markdown file, and all the associated images.

Inside each markdown file, you will find the following structure:

```markdown
---
tags: GeneratedJournal
---
[//]: # (The GeneratedJournal tag is added to help you differentiate from new entries)

[//]: # (This is the gallery of images)
```img-gallery
path: 2026-08-14
type: horizontal
height: 240
```.

# Title of your journal...

The content of your journal...
```

## License

This project is licensed under MIT or Apache-2.0 . In other words, do whatever you want with it 😊.