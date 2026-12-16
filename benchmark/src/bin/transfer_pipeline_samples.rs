//! One run of the sampled transfer comparison, written as evidence.
//!
//! Usage: `keep-transfer-pipeline-samples <order> <samples> <warmup> <dir>`,
//! where `<order>` is `pipeline-first` or `copy-loop-first`. The run writes
//! `<dir>/samples.tsv` (every timed sample) and `<dir>/summary.tsv` (p50,
//! p90, p99 and maximum per workload and clock). It refuses to overwrite
//! either file and refuses to run as an unoptimized build.
//!
//! `keep-transfer-pipeline-samples summarize <samples.tsv>...` instead
//! recomputes the five-run `summary-all.tsv` from recorded `samples.tsv`
//! files, numbering runs in argument order, and writes it to standard
//! output. It measures nothing, so any build profile may run it.

#![deny(warnings)]
#![forbid(unsafe_code)]

use std::env;
use std::error::Error;
use std::fmt;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use keep_benchmark::{
    BuildProfile, ReportError, TransferRunOrder, TransferSampleError, TransferSampleRecord,
    TransferSampleSettings,
};

fn main() -> Result<(), RunError> {
    let mut arguments = env::args().skip(1).peekable();
    if arguments.peek().map(String::as_str) == Some("summarize") {
        return summarize(arguments.skip(1));
    }
    BuildProfile::current()
        .require_optimized()
        .map_err(RunError::Build)?;
    let arguments = Arguments::parse(arguments)?;
    let record = TransferSampleRecord::collect(arguments.order, arguments.settings)
        .map_err(RunError::Sample)?;
    write_new(&arguments.directory.join("samples.tsv"), |output| {
        record.write_samples(output)
    })?;
    write_new(&arguments.directory.join("summary.tsv"), |output| {
        record.write_summary(output)
    })
}

fn summarize(paths: impl Iterator<Item = String>) -> Result<(), RunError> {
    let mut runs = Vec::new();
    for path in paths.map(PathBuf::from) {
        let file = File::open(&path).map_err(|source| RunError::Open {
            path: path.clone(),
            source,
        })?;
        runs.push(
            TransferSampleRecord::read_samples(BufReader::new(file)).map_err(RunError::Sample)?,
        );
    }
    if runs.is_empty() {
        return Err(RunError::Usage);
    }
    let mut output = BufWriter::new(io::stdout().lock());
    TransferSampleRecord::write_summary_table(&runs, &mut output).map_err(RunError::Sample)?;
    output
        .flush()
        .map_err(|source| RunError::Sample(TransferSampleError::Output { source }))
}

struct Arguments {
    order: TransferRunOrder,
    settings: TransferSampleSettings,
    directory: PathBuf,
}

impl Arguments {
    fn parse(mut arguments: impl Iterator<Item = String>) -> Result<Self, RunError> {
        let order = arguments
            .next()
            .as_deref()
            .and_then(TransferRunOrder::parse)
            .ok_or(RunError::Usage)?;
        let samples = count(arguments.next())?;
        let warmup = count(arguments.next())?;
        let directory = arguments.next().map(PathBuf::from).ok_or(RunError::Usage)?;
        if arguments.next().is_some() {
            return Err(RunError::Usage);
        }
        let settings = TransferSampleSettings::new(samples, warmup).map_err(RunError::Sample)?;
        Ok(Self {
            order,
            settings,
            directory,
        })
    }
}

fn count(argument: Option<String>) -> Result<usize, RunError> {
    argument
        .and_then(|text| text.parse::<usize>().ok())
        .ok_or(RunError::Usage)
}

fn write_new(
    path: &Path,
    write: impl FnOnce(&mut BufWriter<File>) -> Result<(), TransferSampleError>,
) -> Result<(), RunError> {
    let file = File::create_new(path).map_err(|source| RunError::Create {
        path: path.to_owned(),
        source,
    })?;
    let mut output = BufWriter::new(file);
    write(&mut output).map_err(RunError::Sample)?;
    output
        .flush()
        .map_err(|source| RunError::Sample(TransferSampleError::Output { source }))
}

/// Why a run produced no evidence.
enum RunError {
    Usage,
    Build(ReportError),
    Sample(TransferSampleError),
    Create { path: PathBuf, source: io::Error },
    Open { path: PathBuf, source: io::Error },
}

impl fmt::Debug for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)?;
        let mut source = self.source();
        while let Some(cause) = source {
            write!(formatter, ": {cause}")?;
            source = cause.source();
        }
        Ok(())
    }
}

impl fmt::Display for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage => formatter.write_str(
                "usage: keep-transfer-pipeline-samples \
                 <pipeline-first|copy-loop-first> <samples> <warmup> <dir> \
                 | summarize <samples.tsv>...",
            ),
            Self::Build(error) => fmt::Display::fmt(error, formatter),
            Self::Sample(error) => fmt::Display::fmt(error, formatter),
            Self::Create { path, .. } => {
                write!(formatter, "could not create `{}`", path.display())
            }
            Self::Open { path, .. } => write!(formatter, "could not open `{}`", path.display()),
        }
    }
}

impl Error for RunError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Usage => None,
            Self::Build(error) => error.source(),
            Self::Sample(error) => error.source(),
            Self::Create { source, .. } | Self::Open { source, .. } => Some(source),
        }
    }
}
