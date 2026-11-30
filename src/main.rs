use chrono::{DateTime, NaiveDate};
use libheif_rs::{ColorSpace, HeifContext, LibHeif, RgbChroma};
use regex::regex;
use scraper::{ElementRef, Html, Selector};
use std::collections::HashMap;
use std::fmt::{Debug, Display, Formatter};
use std::fs::OpenOptions;
use std::io::Write;
use std::process::Command;

const APPLE_EPOCH_OFFSET: i64 = 978_307_200;

const DARKTABLE_INSTALLATION_LOCATION: &str = "/Applications/darktable.app/Contents/MacOS/darktable-cli";

const ENTRIES_DIR: &str = "AppleJournalEntries/Entries";
const RESOURCES_DIR: &str = "AppleJournalEntries/Resources";

fn main() {
    _ = std::fs::remove_dir_all("output");
    std::fs::create_dir("output").unwrap();

    let mut journal_entries = std::fs::read_dir(ENTRIES_DIR).unwrap()
        .map(|file| {
            let path = file.unwrap().path();

            let contents = std::fs::read_to_string(path).unwrap();
            JournalEntry::from_html_page(Html::parse_document(&contents))
        })
        .collect::<Vec<_>>();

    journal_entries.sort_by(|a, b| a.date.cmp(&b.date));

    for entry in journal_entries {
        entry.create_or_append_to_file_folder("output");
    }
}

#[derive(Debug, Hash, Eq, PartialOrd, Ord, PartialEq)]
enum Image {
    Heic(String),
    Dng(String),
    ObsidianSupported(String),
}
impl Image {
    fn from_file_name_and_extension(path: String) -> Self {
        if regex!(".*\\.(heic|HEIC)").is_match(&path) {
            Image::Heic(path)
        } else if regex!(".*\\.(dng)").is_match(&path) {
            Image::Dng(path)
        } else if regex!(".*\\.(avif|bmp|gif|jpeg|jpg|png|svg|webp)").is_match(&path) {
            Image::ObsidianSupported(path)
        } else {
            panic!("Unknown file suffix: {path:?}");
        }
    }

    fn file_name(&self) -> &str {
        self.file_name_and_extension().rsplit_once(".").unwrap().0
    }

    fn file_name_and_extension(&self) -> &str {
        match &self {
            Image::Heic(path) => {path}
            Image::Dng(path) => {path}
            Image::ObsidianSupported(path) => {path}
        }
    }
    fn path_from_journal_root(&self) -> String {
        format!("{RESOURCES_DIR}/{}", self.file_name_and_extension())
    }

    fn metadata(&self) -> Option<ImageMetadata> {
        let meta_data_path = format!("{}/{}.json", RESOURCES_DIR, self.file_name());

        let content = std::fs::read_to_string(meta_data_path).ok()?;

        Some(ImageMetadata::from_json(content))
    }
}

struct ImageMetadata {
    date: Option<NaiveDate>,
}
impl ImageMetadata {
    fn from_json(content: String) -> Self {
        let json = json::parse(&content).unwrap();
        let date = json["date"].as_number().and_then(|date|{
            let date_str = date.to_string();
            let mut parts = date_str.split('.');

            let secs = parts.next()?.parse::<i64>().unwrap();
            let nanos = parts.next().unwrap_or("0").parse::<u32>().unwrap();

            DateTime::from_timestamp(secs + APPLE_EPOCH_OFFSET, nanos)
                .map(|date_time| date_time.date_naive())
        });

        Self {
            date
        }
    }
}

#[derive(Debug, Hash, Eq, PartialOrd, Ord, PartialEq)]
struct JournalEntry {
    title: Option<String>,
    date: NaiveDate,
    text: String,
    images: Vec<Image>,
}

impl JournalEntry {
    pub fn from_html_page(html: Html) -> Self {
        let title = Self::read_title(&html);
        let date = Self::read_date(&html);
        let images = Self::read_images(&html);
        let text = Self::read_text_content(html);

        Self {
            title,
            date,
            text,
            images,
        }
    }


    fn read_title(html: &Html) -> Option<String> {
        let title = html.select(&Selector::parse(".title").unwrap())
            .next().unwrap()
            .text().collect::<String>();

        let title = if !title.trim().is_empty() {
            Some(title)
        } else {
            None
        };

        title
    }

    fn read_date(html: &Html) -> NaiveDate {
        let date_str: String = html.select(&Selector::parse(".pageHeader").unwrap())
            .next().unwrap()
            .text()
            .collect();

        NaiveDate::parse_from_str(&date_str, "%A, %B %d, %Y").unwrap()
    }

    fn read_images(html: &Html) -> Vec<Image> {
        html.select(&Selector::parse(".assetGrid img:not(.mediaPlayIcon):not(.mediaTypeIcon):not(.audioQuoteBubble)").unwrap())
            .map(|image| image.attr("src").unwrap())
            .map(|relative_path| relative_path.strip_prefix("../Resources/").unwrap().to_string())
            .map(Image::from_file_name_and_extension)
            .collect::<Vec<_>>()
    }

    fn read_text_content(html: Html) -> String {
        let text = html.select(&Selector::parse(".bodyText > *").unwrap())
            .filter_map(|paragraph| {
                Self::paragraph_to_text(paragraph)
            })
            .fold(String::default(), |mut acc, str| {
                acc.push_str(&str);
                acc.push('\n');
                acc
            });

        Self::replace_with_obsidian_safe_versions(text)
    }


    fn paragraph_to_text(el: ElementRef) -> Option<String> {
        match el.attr("class")? {
            "p2" => Some(Self::p2_to_text(el)),
            "ul1" => Some(Self::ul1_to_text(el)),
            "ol1" => Some(Self::ol_to_text(el)),
            "p1" | "p3" | "p4" | "p5" => None,
            x => {
                println!("Received unknown paragraph class: {}", x);
                None
            },
        }
    }

    fn p2_to_text(el: ElementRef) -> String {
        let mut str: String = el.text().collect();
        str.push('\n');
        str
    }

    fn ul1_to_text(el: ElementRef) -> String {
        el.select(&Selector::parse("li > .s3").unwrap())
            .map(|li| li.text().collect::<String>())
            .map(|li| {
                let mut str = "- ".to_string();
                str.push_str(&li);
                str.push('\n');
                str
            })
            .fold(String::default(), |mut acc, str| {
                acc.push_str(&str);
                acc
            })
    }

    fn ol_to_text(el: ElementRef) -> String {
        el.select(&Selector::parse(".s2").unwrap())
            .map(|li| li.text().collect::<String>())
            .enumerate()
            .map(|(idx, li)| {
                let mut str = idx.to_string();
                str.push_str(&li);
                str.push('\n');
                str
            })
            .fold(String::default(), |mut acc, str| {
                acc.push_str(&str);
                acc
            })
    }


    fn replace_with_obsidian_safe_versions(str: String) -> String {
        str
            .replace(" ", "")
            .replace("¯\\_(ツ)_/¯", "`¯\\_(ツ)_/¯`")
    }


    fn most_common_image_date(&self) -> Option<NaiveDate> {
        self.images.iter()
            .filter_map(|image| image.metadata().and_then(|metadata| metadata.date))
            .fold(HashMap::new(), |mut acc, item| {
                *acc.entry(item).or_insert(0usize) += 1;
                acc
            })
            .iter()
            .max_by_key(|(_date, count)| *count)
            .map(|(date, _count)| date)
            .cloned()
    }

    pub fn formatted_date(&self) -> String {
        self.date.format("%Y-%m-%d").to_string()
    }

    pub fn create_or_append_to_file_folder(&self, dir: &str) {
        let title = self.formatted_date();
        let content = self.to_string();

        let file_folder_path = format!("{dir}/{title}");
        let file_path = format!("{file_folder_path}/{title}.md");

        if !std::fs::exists(&file_folder_path).unwrap() {
            std::fs::create_dir(&file_folder_path).unwrap();
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&file_path).unwrap();

        writeln!(file, "---\ntags:\n  - GeneratedJournal\n---\n").unwrap();

        if let Some(avg_date) = self.most_common_image_date()
            && avg_date != self.date
        {
            writeln!(file, "> [!warning] Entry date may be incorrect.\n> Photo dates indicate this is potentially from {}?", avg_date).unwrap();
        }

        file.write_all(content.as_bytes()).unwrap();

        let mut lib_heif = LibHeif::new();

        for image in &self.images {
            match &image {
                Image::Heic(_) => {
                    let new_path = format!("{}/{}.jpeg", file_folder_path, image.file_name());

                    heic_to_jpeg(&mut lib_heif, &image.path_from_journal_root(), &new_path);
                }
                Image::Dng(_) => {
                    let new_path = format!("{}/{}.png", file_folder_path, image.file_name());

                    dng_to_png(&image.path_from_journal_root(), &new_path);
                }
                Image::ObsidianSupported(_) => {
                    let old_path = image.path_from_journal_root();
                    let new_path = format!("{file_folder_path}/{}.jpeg", image.file_name());

                    repair_and_copy_as_jpeg(&old_path, &new_path);
                }
            }
        }
    }
}
impl Display for JournalEntry {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if !self.images.is_empty() {
            write!(f, "```img-gallery\npath: {}\ntype: horizontal\nheight: 240\n```\n\n", self.formatted_date())?;
        }

        if let Some(title) = &self.title {
            write!(f, "# {title}\n\n")?;
        }

        write!(f, "{}", self.text)?;

        Ok(())
    }
}


fn repair_and_copy_as_jpeg(input: &str, output: &str) {
    let result = Command::new("sips")
        .args(["-s", "format", "jpeg"])
        .arg(input)
        .arg("--out")
        .arg(output)
        .output().unwrap();

    if !result.status.success() {
        panic!(
            "sips failed: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}

fn dng_to_png(input_file_path: &str, output_file_path: &str) {
    let status = Command::new(DARKTABLE_INSTALLATION_LOCATION)
        .arg(input_file_path)
        .arg(output_file_path)
        .status()
        .unwrap();

    if !status.success() {
        panic!("darktable-cli failed with status: {status}");
    }
}

fn heic_to_jpeg(lib_heif: &mut LibHeif, input_file_path: &str, output_file_path: &str) {
    println!("{input_file_path}");
    let context = HeifContext::read_from_file(input_file_path).unwrap();
    let handle = context.primary_image_handle().unwrap();

    let decoded = lib_heif.decode(&handle, ColorSpace::Rgb(RgbChroma::Rgb), None).unwrap();

    let width = decoded.width() as usize;
    let height = decoded.height() as usize;
    let row_bytes = width * 3;

    let plane = decoded
        .planes()
        .interleaved
        .unwrap();

    if plane.stride < row_bytes || plane.data.len() < plane.stride * height {
        panic!("decoded RGB plane has an unexpected layout");
    }

    let mut pixels = Vec::with_capacity(row_bytes * height);

    for y in 0..height {
        let start = y * plane.stride;
        pixels.extend_from_slice(&plane.data[start..start + row_bytes]);
    }

    let image = image::RgbImage::from_raw(
        width as u32,
        height as u32,
        pixels,
    ).ok_or("could not construct RGB image").unwrap();

    image.save_with_format(output_file_path, image::ImageFormat::Jpeg).unwrap();
}