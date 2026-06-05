use regex::Regex;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::time::Duration;

// Helper to turn raw bytes into standard MAC address format
fn format_mac(bytes: &[u8]) -> String {
    if bytes.len() >= 6 {
        format!(
            "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5]
        )
    } else {
        "Unknown".to_string()
    }
}

fn main() {
    let port_name = "COM4";
    let baud_rate = 115_200;

    // Target mac, all lowercase, for target sniffing
    let target_mac = "72:3f:25:c8:69:f4";

    println!("Attempting to connect to {}...", port_name);

    let port = serialport::new(port_name, baud_rate)
        .timeout(Duration::from_millis(1000))
        .open()
        .expect("Failed to open serial port.");

    let mut reader = BufReader::new(port);
    let mut line_buffer = String::new();

    // Regex to grab the RSSI and the raw data array
    let rssi_regex = Regex::new(r"rssi:\s*(\d+)").unwrap();
    let data_regex = Regex::new(r"data:\s*\[([0-9,\s]+)\]").unwrap();

    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .append(true)
        .open("radar_data.csv")
        .unwrap();

    writeln!(file, "Timestamp_ms,Target,RSSI_dBm").unwrap();
    println!("Filtering for MAC: {}...", target_mac);

    let start_time = std::time::Instant::now();

    loop {
        line_buffer.clear();
        match reader.read_line(&mut line_buffer) {
            Ok(_) => {
                if let Some(data_caps) = data_regex.captures(&line_buffer) {
                    let byte_strs: Vec<&str> = data_caps[1].split(',').map(|s| s.trim()).collect();
                    let bytes: Vec<u8> = byte_strs
                        .iter()
                        .filter_map(|s| s.parse::<u8>().ok())
                        .collect();

                    if bytes.len() >= 24 {
                        let rx_mac = format_mac(&bytes[4..10]);
                        let tx_mac = format_mac(&bytes[10..16]);

                        println!("rx {:?}, tx: {:?}", rx_mac, tx_mac);

                        if tx_mac == target_mac || rx_mac == target_mac {
                            if let Some(rssi_caps) = rssi_regex.captures(&line_buffer) {
                                if let Ok(raw_rssi) = rssi_caps[1].parse::<u16>() {
                                    let dbm = (raw_rssi as i16) - 256;
                                    let elapsed_ms = start_time.elapsed().as_millis();

                                    println!(
                                        "Match! [TX: {} -> RX: {}] | Power: {} dBm",
                                        tx_mac, rx_mac, dbm
                                    );

                                    if let Err(e) =
                                        writeln!(file, "{},{},{}", elapsed_ms, target_mac, dbm)
                                    {
                                        eprintln!("Couldn't write to file: {}", e);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => (),
            Err(e) => eprintln!("Error reading serial port: {:?}", e),
        }
    }
}
