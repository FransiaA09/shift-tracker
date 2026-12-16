//! T2.8 spike: Hebrew RTL PDF with Typst as a library. Usage: pdfspike <data.json> <out.pdf>
use std::time::Instant;

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst_layout::PagedDocument;
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

const TEMPLATE: &str = include_str!("../assets/report.typ");
const FONTS: [&[u8]; 4] = [
    include_bytes!("../assets/NotoSansHebrew-Regular.ttf"),
    include_bytes!("../assets/NotoSansHebrew-Bold.ttf"),
    include_bytes!("../assets/NotoSans-Regular.ttf"),
    include_bytes!("../assets/NotoSans-Bold.ttf"),
];

fn vfile(p: &str) -> FileId {
    FileId::new(RootedPath::new(VirtualRoot::Project, VirtualPath::new(p).expect("path")))
}

struct ReportWorld {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    main: Source,
    data_id: FileId,
    data: Bytes,
}

impl ReportWorld {
    fn new(data_json: Vec<u8>) -> Self {
        let fonts: Vec<Font> = FONTS
            .iter()
            .flat_map(|b| Font::iter(Bytes::new(*b)))
            .collect();
        let book = FontBook::from_fonts(&fonts);
        let main_id = vfile("/report.typ");
        Self {
            library: LazyHash::new(Library::builder().build()),
            book: LazyHash::new(book),
            fonts,
            main: Source::new(main_id, TEMPLATE.to_string()),
            data_id: vfile("/data.json"),
            data: Bytes::new(data_json),
        }
    }
}

// Only two files exist for the compiler: the template and the data. No disk, no network.
impl World for ReportWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }
    fn main(&self) -> FileId {
        self.main.id()
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            Ok(self.main.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.data_id {
            Ok(self.data.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }
    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None // deterministic: no clock inside the template
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).expect("read data");
    let t = Instant::now();
    let world = ReportWorld::new(data);
    let doc: PagedDocument = typst::compile(&world).output.unwrap_or_else(|e| {
        panic!("compile failed: {e:?}");
    });
    let pdf = typst_pdf::pdf(&doc, &typst_pdf::PdfOptions::default())
        .unwrap_or_else(|e| panic!("pdf failed: {e:?}"));
    std::fs::write(&args[2], &pdf).expect("write pdf");
    eprintln!("rendered {} bytes in {:?}", pdf.len(), t.elapsed());
}
