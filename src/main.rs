use std::{
    env::args,
    error::Error,
    fs::File,
    io::{self, BufReader, BufWriter},
    process::exit,
};

use yamu::{html_rederer, inline};

const HELP_MESSAGE: &str = r#"
usage: yamu [option]

options:
    -h --help       show this text
    -v --version    show the version number
    -o --output     a file to write the output to. stdout if omitted
    -i --input      a yamu source file to read from. stdin if omitted
"#;

type Res<T> = Result<T, Box<dyn Error>>;

trait Command {
    fn run(&mut self) -> Res<()>;
}

struct ShowHelpMessage;
impl Command for ShowHelpMessage {
    fn run(&mut self) -> Res<()> {
        println!("{}", HELP_MESSAGE.trim());
        Ok(())
    }
}

struct ShowVersionMessage;
impl Command for ShowVersionMessage {
    fn run(&mut self) -> Res<()> {
        println!("{}", env!("CARGO_PKG_VERSION"));
        Ok(())
    }
}

struct CompileCommand {
    input: Box<dyn io::Read>,
    output: Box<dyn io::Write>,
}

impl Command for CompileCommand {
    fn run(&mut self) -> Res<()> {
        let mut buf = vec![];
        self.input.read_to_end(&mut buf)?;
        let mut parser = inline::Parser::new(buf.as_ref());
        let content = parser.parse();
        html_rederer::render_rich_text(&content, &mut self.output)?;
        Ok(())
    }
}

fn parse_args() -> Res<Box<dyn Command>> {
    let mut args = args();
    let _prog_name = args.next();

    let mut input: Option<Box<dyn io::Read>> = None;
    let mut output: Option<Box<dyn io::Write>> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Box::new(ShowHelpMessage)),
            "-v" | "--version" => return Ok(Box::new(ShowVersionMessage)),
            f @ ("-i" | "--input") => {
                let Some(infile) = args.next() else {
                    return Err(format!("missing input file path for {f:?} flag").into());
                };
                let file = File::open(infile)?;
                input.replace(Box::new(BufReader::new(file)));
            }
            f @ ("-o" | "--ouput") => {
                let Some(out) = args.next() else {
                    return Err(format!("missing output file path for {f:?} flag").into());
                };
                let file = File::create(out)?;
                output.replace(Box::new(BufWriter::new(file)));
            }
            f => {
                return Err([format!("Unknown flag {f:?}"), HELP_MESSAGE.to_string()]
                    .join("\n")
                    .into());
            }
        }
    }

    let compile_command = CompileCommand {
        input: input.unwrap_or(Box::new(BufReader::new(io::stdin()))),
        output: output.unwrap_or(Box::new(BufWriter::new(io::stdout()))),
    };
    Ok(Box::new(compile_command))
}

fn run() -> Res<()> {
    let mut command = parse_args()?;
    command.run()
}

fn main() {
    match run() {
        Ok(_) => (),
        Err(err) => {
            eprintln!("{err}");
            exit(1);
        }
    }
}
