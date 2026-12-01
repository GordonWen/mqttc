//! Local benchmark broker, fixture generator and probe.
//!
//! ```text
//! mqttc-test-broker --port 1883 --prepare 200
//! mqttc-test-broker --port 1883 --v5-port 1884 --stream 10
//! mqttc-test-broker --probe-only --port 1883 --probe-topic "mqttc/mvp/#"
//! ```
//!
//! Starts a rumqttd server, optionally publishes retained fixture messages,
//! optionally streams at N msg/s, prints `READY`, then runs until killed.
//! `--fixture-only` and `--probe-only` talk to an already running broker and
//! exit instead.
//!
//! The same crate is embedded as a library by `core/tests` and the benchmark
//! scripts (`tools/bench`), so every measurement runs against one identical
//! broker configuration. `mqttc-test-broker --help` prints every flag.

use std::io::Write;
use std::thread;
use std::time::Duration;

use mqttc_test_broker::{probe, publish_retained, spawn_stream, start_broker, wait_for_port};

const USAGE: &str = "\
mqttc-test-broker - local MQTT broker, fixture generator and probe

Usage:
  mqttc-test-broker [OPTIONS]
  mqttc-test-broker --fixture-only [OPTIONS]
  mqttc-test-broker --probe-only [OPTIONS]
  mqttc-test-broker --help

Broker:
  --port <PORT>            3.1.1 listener port (default: 1883)
  --v5-port <PORT>         additionally listen for MQTT 5.0 on PORT

Fixture:
  --prepare <N>            publish N retained messages after the broker starts
  --fixture-prefix <P>     topic prefix, messages land on P/000... (default: mqttc/mvp)
  --fixture-only           publish the fixture to a running broker, then exit

Stream:
  --stream <RATE>          publish RATE messages per second
  --stream-topic <TOPIC>   stream topic (default: mqttc/mvp/stream)

Probe:
  --probe                  subscribe once after start and print the message count
  --probe-only             only probe a running broker, then exit
  --probe-topic <TOPIC>    subscription filter (default: mqttc/mvp/#)
  --probe-wait <SECS>      seconds spent collecting messages (default: 3)

Other:
  --help, -h               print this text and exit

Startup lines are BROKER / FIXTURE / STREAM / PROBE, then READY. An unknown
option, a missing value or an unparsable value exits with status 2: silent
fallbacks to defaults would quietly skew a benchmark.
";

struct Args {
    port: u16,
    v5_port: Option<u16>,
    prepare: usize,
    stream: u32,
    stream_topic: String,
    probe: bool,
    probe_only: bool,
    probe_topic: String,
    probe_wait: u64,
    fixture_only: bool,
    fixture_prefix: String,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            port: 1883,
            v5_port: None,
            prepare: 0,
            stream: 0,
            stream_topic: "mqttc/mvp/stream".to_string(),
            probe: false,
            probe_only: false,
            probe_topic: "mqttc/mvp/#".to_string(),
            probe_wait: 3,
            fixture_only: false,
            fixture_prefix: "mqttc/mvp".to_string(),
        }
    }
}

/// `Ok(None)` means "--help was given: print USAGE and exit successfully".
fn parse_args() -> Result<Option<Args>, String> {
    let mut args = Args::default();
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < argv.len() {
        let flag = argv[i].as_str();
        let took_value = match flag {
            "--help" | "-h" => return Ok(None),
            "--port" => {
                args.port = number(&take_value(&argv, i, flag)?, flag)?;
                true
            }
            "--v5-port" => {
                args.v5_port = Some(number(&take_value(&argv, i, flag)?, flag)?);
                true
            }
            "--prepare" => {
                args.prepare = number(&take_value(&argv, i, flag)?, flag)?;
                true
            }
            "--stream" => {
                args.stream = number(&take_value(&argv, i, flag)?, flag)?;
                true
            }
            "--stream-topic" => {
                args.stream_topic = take_value(&argv, i, flag)?;
                true
            }
            "--probe" => {
                args.probe = true;
                false
            }
            "--probe-only" => {
                args.probe = true;
                args.probe_only = true;
                false
            }
            "--probe-topic" => {
                args.probe_topic = take_value(&argv, i, flag)?;
                true
            }
            "--probe-wait" => {
                args.probe_wait = number(&take_value(&argv, i, flag)?, flag)?;
                true
            }
            "--fixture-only" => {
                args.fixture_only = true;
                false
            }
            "--fixture-prefix" => {
                args.fixture_prefix = take_value(&argv, i, flag)?;
                true
            }
            other => return Err(format!("unknown option {other:?}")),
        };
        i += if took_value { 2 } else { 1 };
    }
    Ok(Some(args))
}

fn take_value(argv: &[String], i: usize, flag: &str) -> Result<String, String> {
    argv.get(i + 1)
        .cloned()
        .ok_or_else(|| format!("{flag} needs a value"))
}

fn number<T>(raw: &str, flag: &str) -> Result<T, String>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    raw.parse::<T>()
        .map_err(|err| format!("{flag} expects a number, got {raw:?}: {err}"))
}

fn main() {
    let args = match parse_args() {
        Ok(Some(args)) => args,
        Ok(None) => {
            println!("{USAGE}");
            return;
        }
        Err(err) => {
            eprintln!("error: {err}\n\n{USAGE}");
            std::process::exit(2);
        }
    };

    if args.probe_only {
        match probe(
            args.port,
            &args.probe_topic,
            Duration::from_secs(args.probe_wait),
        ) {
            Ok(count) => {
                println!("PROBE topic={} count={count}", args.probe_topic);
                let _ = std::io::stdout().flush();
            }
            Err(err) => {
                eprintln!("probe failed: {err}");
                std::process::exit(1);
            }
        }
        return;
    }

    if args.fixture_only {
        match publish_retained(args.port, &args.fixture_prefix, args.prepare) {
            Ok(()) => {
                println!(
                    "FIXTURE retained={} topic={}/#",
                    args.prepare, args.fixture_prefix
                );
                let _ = std::io::stdout().flush();
            }
            Err(err) => {
                eprintln!("fixture failed: {err}");
                std::process::exit(1);
            }
        }
        return;
    }

    let _broker = match args.v5_port {
        Some(v5) => {
            println!("BROKER v4=127.0.0.1:{} v5=127.0.0.1:{v5}", args.port);
            mqttc_test_broker::start_broker_dual(args.port, v5)
        }
        None => {
            println!("BROKER v4=127.0.0.1:{}", args.port);
            start_broker(args.port)
        }
    };

    if !wait_for_port(args.port, Duration::from_secs(10)) {
        eprintln!("broker did not start on port {}", args.port);
        std::process::exit(1);
    }

    if args.prepare > 0 {
        match publish_retained(args.port, &args.fixture_prefix, args.prepare) {
            Ok(()) => println!(
                "FIXTURE retained={} topic={}/#",
                args.prepare, args.fixture_prefix
            ),
            Err(err) => {
                eprintln!("fixture failed: {err}");
                std::process::exit(1);
            }
        }
    }

    let _stream = if args.stream > 0 {
        match spawn_stream(args.port, &args.stream_topic, args.stream) {
            Ok(handles) => {
                println!("STREAM rate={} topic={}", args.stream, args.stream_topic);
                Some(handles)
            }
            Err(err) => {
                eprintln!("stream failed: {err}");
                None
            }
        }
    } else {
        None
    };

    if args.probe {
        match probe(
            args.port,
            &args.probe_topic,
            Duration::from_secs(args.probe_wait),
        ) {
            Ok(count) => println!("PROBE topic={} count={count}", args.probe_topic),
            Err(err) => eprintln!("probe failed: {err}"),
        }
    }

    println!("READY");
    let _ = std::io::stdout().flush();
    loop {
        thread::sleep(Duration::from_secs(3600));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Argv-driven parsing lives behind `std::env::args`, so these checks cover
    /// the helpers it is built from rather than the flag table itself.
    #[test]
    fn missing_value_is_reported_with_the_flag() {
        let argv: Vec<String> = vec!["--port".to_string()];
        let err = take_value(&argv, 0, "--port").unwrap_err();
        assert!(err.contains("--port"), "{err}");
    }

    #[test]
    fn unparsable_number_is_reported_with_the_flag() {
        let err = number::<u16>("1883x", "--port").unwrap_err();
        assert!(err.contains("--port") && err.contains("1883x"), "{err}");
        assert_eq!(number::<u16>("1883", "--port").unwrap(), 1883);
    }
}
