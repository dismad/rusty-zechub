use anyhow::{Context, Result};
use bip39::{Language, Mnemonic};
use chrono::{DateTime, TimeZone, Utc};
use clearscreen;
use dialoguer::Select;
use reqwest::blocking::Client;
use serde_json::Value;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

struct ZcashClient {
    url: String,
    username: String,
    password: String,
    http: Client,
}

impl ZcashClient {
    fn new(rpc_url: &str, cookie_path: Option<&PathBuf>) -> Result<Self> {
        let mut username = String::new();
        let mut password = String::new();

        // Explicit path takes priority, otherwise try common locations
        let paths_to_try: Vec<PathBuf> = if let Some(p) = cookie_path {
            vec![p.clone()]
        } else {
            vec![
                PathBuf::from("/var/lib/zebrad-rpc/.cookie"),
                PathBuf::from(format!(
                    "{}/.cache/zebra/.cookie",
                    std::env::var("HOME").unwrap_or_default()
                )),
                PathBuf::from("./.cookie"),
            ]
        };

        for path in &paths_to_try {
            if path.exists() {
                let content = fs::read_to_string(path)
                    .context(format!("Failed to read cookie at {:?}", path))?;
                if let Some(pos) = content.find(':') {
                    username = "__cookie__".to_string();
                    password = content[pos + 1..].trim().to_string();
                    println!("Using cookie: {}", path.display());
                    break;
                }
            }
        }

        if username.is_empty() {
            eprintln!("Warning: no valid cookie found — RPC may fail if auth is required");
        }

        let http = Client::new();
        let instance = Self {
            url: rpc_url.to_string(),
            username,
            password,
            http,
        };

        // Quick connectivity check
        instance.call("getinfo", None)?;
        println!("Successfully connected to Zebra node at {}\n", rpc_url);
        Ok(instance)
    }

    fn call(&self, method: &str, params: Option<Value>) -> Result<Value> {
        let params = params.unwrap_or(Value::Array(vec![]));
        let body = serde_json::json!({
            "jsonrpc": "1.0",
            "id": "rusty-zechub",
            "method": method,
            "params": params
        });
        let resp = self
            .http
            .post(&self.url)
            .basic_auth(&self.username, Some(&self.password))
            .json(&body)
            .send()
            .context(format!("RPC call to {} failed", method))?;
        let json: Value = resp.json().context("Failed to parse JSON-RPC response")?;
        if let Some(err) = json.get("error") {
            if !err.is_null() {
                anyhow::bail!("RPC error: {}", err);
            }
        }
        Ok(json["result"].clone())
    }
}

fn parse_args() -> (String, Option<PathBuf>) {
    let mut rpc_url = std::env::var("ZEBRA_RPC_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:8232".to_string());
    let mut cookie: Option<PathBuf> = std::env::var("ZEBRA_COOKIE_PATH")
        .ok()
        .map(PathBuf::from);

    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--rpc-url" => {
                if i + 1 < args.len() {
                    rpc_url = args[i + 1].clone();
                    i += 2;
                } else {
                    eprintln!("--rpc-url requires a value");
                    std::process::exit(1);
                }
            }
            "--cookie" => {
                if i + 1 < args.len() {
                    cookie = Some(PathBuf::from(&args[i + 1]));
                    i += 2;
                } else {
                    eprintln!("--cookie requires a path");
                    std::process::exit(1);
                }
            }
            "--help" | "-h" => {
                println!(
                    "Usage: rusty-zechub [OPTIONS]\n\n\
                     Options:\n\
                       --rpc-url <URL>     Zebra RPC endpoint (default: http://127.0.0.1:8232)\n\
                       --cookie <PATH>     Path to Zebra .cookie file\n\
                       -h, --help          Show this help\n\n\
                     Environment variables:\n\
                       ZEBRA_RPC_URL       Same as --rpc-url\n\
                       ZEBRA_COOKIE_PATH   Same as --cookie"
                );
                std::process::exit(0);
            }
            other => {
                eprintln!("Unknown argument: {}", other);
                std::process::exit(1);
            }
        }
    }

    (rpc_url, cookie)
}

fn clear() {
    let _ = clearscreen::clear();
}

fn main() -> Result<()> {
    let (rpc_url, cookie_path) = parse_args();
    let client = ZcashClient::new(&rpc_url, cookie_path.as_ref())?;

    loop {
        clear();
        let options = [
            "Display Mnemonic",
            "Visualize Mempool",
            "Blockchain Detail",
            "Extract Supply Info",
            "Extract Supply Info at Block",
            "List Transactions of Block",
            "Transaction Detail",
            "Transaction Type",
            "Transaction Date",
            "Block Detail",
            "Block Date",
            "Peer Details",
            "Exit",
        ];
        let selection = Select::new()
            .with_prompt("Rusty-Zechub")
            .items(&options)
            .default(0)
            .interact()?;
        clear();
        match selection {
            0 => display_mnemonic()?,
            1 => visualize_mempool(&client)?,
            2 => {
                get_blockchain_info(&client, false)?;
            }
            3 => extract_supply_info(&client)?,
            4 => extract_supply_at_block(&client)?,
            5 => list_block_transactions(&client)?,
            6 => {
                transaction_detail(&client, false)?;
            }
            7 => transaction_type(&client)?,
            8 => transaction_date(&client)?,
            9 => block_detail(&client)?,
            10 => block_date(&client)?,
            11 => peer_details(&client)?,
            12 => {
                println!("Goodbye!");
                break;
            }
            _ => unreachable!(),
        }
        if selection != 12 {
            print!("\nPress Enter to return to menu...");
            io::stdout().flush()?;
            let mut dummy = String::new();
            let _ = io::stdin().read_line(&mut dummy);
        }
    }
    Ok(())
}

fn display_mnemonic() -> Result<()> {
    let mnemonic = Mnemonic::generate_in(Language::English, 24)
        .map_err(|e| anyhow::anyhow!("Failed to generate mnemonic: {}", e))?;
    println!("Generated 24-word BIP39 Mnemonic (English):\n");
    println!("{}", mnemonic);
    println!("\nSave this securely offline. Never share it!");
    Ok(())
}

fn visualize_mempool(client: &ZcashClient) -> Result<()> {
    let mempool = client.call("getrawmempool", Some(serde_json::json!([true])))?;
    println!("Mempool (verbose):\n");
    println!("{}", serde_json::to_string_pretty(&mempool)?);
    if let Some(tx_array) = mempool.as_array() {
        println!("\nTotal transactions in mempool: {}", tx_array.len());
    }
    Ok(())
}

fn get_blockchain_info(client: &ZcashClient, quiet: bool) -> Result<Value> {
    let info = client.call("getblockchaininfo", None)?;
    if !quiet {
        println!("Blockchain Info:\n");
        println!("{}", serde_json::to_string_pretty(&info)?);
    }
    Ok(info)
}

fn get_pool_value(pool: &Value) -> f64 {
    pool["chainValue"]
        .as_f64()
        .or_else(|| pool["chainValueZat"].as_i64().map(|v| v as f64 / 100_000_000.0))
        .unwrap_or(0.0)
}

fn print_supply_with_size(supply_data: &Value, height: Option<i64>, size_data: &Value) {
    if let Some(h) = height {
        println!("At block: {}", h);
    }
    println!("-----------------------------------------------");

    // Size on disk (left-aligned, unchanged style)
    if let Some(size_bytes) = size_data["size_on_disk"].as_u64() {
        let size_gb = size_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
        println!("{:<20}: {:.4} GB", "Chain size on disk", size_gb);
    } else if let Some(block_size) = supply_data["size"].as_u64() {
        let size_mb = block_size as f64 / (1024.0 * 1024.0);
        println!("{:<20}: {:.2} MB", "This block size", size_mb);
    } else {
        println!("{:<20}: (not available)", "Chain size on disk");
    }

    // Estimated + chain height (left-aligned)
    let estimated = size_data["estimatedheight"]
        .as_i64()
        .or_else(|| size_data["estimatedHeight"].as_i64());
    let chain_height = size_data["blocks"].as_i64();

    println!(
        "{:<20}: {}",
        "Estimated Height",
        estimated.map(|v| v.to_string()).unwrap_or_default()
    );
    println!(
        "{:<20}: {}",
        "Chain height",
        chain_height.map(|v| v.to_string()).unwrap_or_default()
    );

    println!("-----------------------------------------------");

    let empty = vec![];
    let pools = supply_data["valuePools"].as_array().unwrap_or(&empty);

    if pools.is_empty() {
        println!("Value pools data not available from this node.");
    } else {
        let preferred = [
            "transparent",
            "sprout",
            "sapling",
            "orchard",
            "ironwood",
            "lockbox",
            "fdldf",
        ];

        for desired in preferred {
            if let Some(pool) = pools.iter().find(|p| {
                p.get("id").and_then(|v| v.as_str()) == Some(desired)
            }) {
                let val = get_pool_value(pool);
                let name = match desired {
                    "transparent" => "Transparent Pool",
                    "sprout" => "Sprout Pool",
                    "sapling" => "Sapling Pool",
                    "orchard" => "Orchard Pool",
                    "ironwood" => "Ironwood Pool",
                    "lockbox" => "Lockbox",
                    "fdldf" => "FDLDF Lockbox",
                    _ => desired,
                };
                println!("{:<20}: {:>18.8} ZEC", name, val);
            }
        }
    }

    // NSM is a separate top-level field (not in valuePools, not part of issued supply)
    if let Some(nsm) = supply_data.get("nsmValueBalance")
        .or_else(|| supply_data.get("nsm_value_balance"))
    {
        let val = get_pool_value(nsm);
        println!("{:<20}: {:>18.8} ZEC", "NSM", val);
    }

    println!("-----------------------------------------------");

    // Total Shielded = only the shielded pools
    let shielded_total: f64 = pools
        .iter()
        .filter(|p| {
            matches!(
                p.get("id").and_then(|v| v.as_str()),
                Some("sprout") | Some("sapling") | Some("orchard") | Some("ironwood")
            )
        })
        .map(get_pool_value)
        .sum();

    println!("{:<20}: {:>18.8} ZEC\n", "Total Shielded", shielded_total);
}

fn extract_supply_info(client: &ZcashClient) -> Result<()> {
    let info = get_blockchain_info(client, true)?;
    let height = info["blocks"].as_i64();
    print_supply_with_size(&info, height, &info);
    Ok(())
}

fn extract_supply_at_block(client: &ZcashClient) -> Result<()> {
    print!("Enter block height: ");
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let block_str = input.trim();
    let block_data = client.call("getblock", Some(serde_json::json!([block_str, 1])))?;
    let chain_info = get_blockchain_info(client, true)?;
    print_supply_with_size(&block_data, block_data["height"].as_i64(), &chain_info);
    Ok(())
}

fn transaction_detail(client: &ZcashClient, quiet: bool) -> Result<Value> {
    print!("Enter txid: ");
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let txid = input.trim();
    let tx = client.call("getrawtransaction", Some(serde_json::json!([txid, 1])))?;
    if !quiet {
        println!("\nTransaction Detail:\n");
        println!("{}", serde_json::to_string_pretty(&tx)?);
    }
    Ok(tx)
}

fn transaction_type(client: &ZcashClient) -> Result<()> {
    let tx = transaction_detail(client, true)?;
    let mut types = vec![];
    let is_coinbase = tx["vin"]
        .as_array()
        .and_then(|vin| vin.get(0))
        .and_then(|v| v["coinbase"].as_str())
        .is_some();
    if let Some(vin) = tx["vin"].as_array() {
        if !vin.is_empty() && !is_coinbase {
            types.push("Transparent Input");
        }
    }
    if let Some(vout) = tx["vout"].as_array() {
        if !vout.is_empty() {
            types.push("Transparent Output");
        }
    }
    if let Some(spends) = tx["vShieldedSpend"].as_array() {
        if !spends.is_empty() {
            types.push("Sapling Spend");
        }
    }
    if let Some(outputs) = tx["vShieldedOutput"].as_array() {
        if !outputs.is_empty() {
            types.push("Sapling Output");
        }
    }
    if let Some(orchard) = tx.get("orchard").and_then(|o| o.get("actions")) {
        if let Some(arr) = orchard.as_array() {
            if !arr.is_empty() {
                types.push("Orchard Action");
            }
        }
    }
    println!("Transaction Type Analysis:");
    if is_coinbase {
        println!(" This is a COINBASE transaction");
    }
    if types.is_empty() && !is_coinbase {
        println!(" This appears to be a special / unknown transaction");
    } else {
        for t in types {
            println!(" {}", t);
        }
    }
    let mut transparent_total = 0.0;
    if let Some(vout) = tx["vout"].as_array() {
        for out in vout {
            if let Some(val) = out["value"].as_f64() {
                transparent_total += val;
            } else if let Some(zat) = out["valueZat"].as_i64() {
                transparent_total += zat as f64 / 100_000_000.0;
            }
        }
    }
    println!("\nTransparent value (outputs): {:.8} ZEC", transparent_total);
    if let Some(vb) = tx["valueBalance"].as_f64() {
        println!("Sapling valueBalance : {:.8} ZEC", vb);
    }
    if let Some(vb_zat) = tx["valueBalanceZat"].as_i64() {
        println!("Sapling valueBalanceZat : {} zats", vb_zat);
    }
    if let Some(orch) = tx.get("orchard") {
        if let Some(vb) = orch["valueBalance"].as_f64() {
            println!("Orchard valueBalance : {:.8} ZEC", vb);
        }
        if let Some(vb_zat) = orch["valueBalanceZat"].as_i64() {
            println!("Orchard valueBalanceZat : {} zats", vb_zat);
        }
    }
    if let Some(height) = tx["height"].as_i64() {
        println!("Mined in block : {}", height);
    }
    if let Some(time) = tx["time"].as_i64() {
        let dt: DateTime<Utc> = Utc.timestamp_opt(time, 0).unwrap();
        println!("Timestamp : {}", dt.to_rfc2822());
    }
    Ok(())
}

fn transaction_date(client: &ZcashClient) -> Result<()> {
    let tx = transaction_detail(client, true)?;
    let timestamp = tx["time"].as_i64().or_else(|| tx["blocktime"].as_i64());
    if let Some(ts) = timestamp {
        let dt: DateTime<Utc> = Utc.timestamp_opt(ts, 0).unwrap();
        println!("Transaction timestamp : {}", dt.to_rfc2822());
        println!("Unix timestamp : {}", ts);
    } else {
        println!("No timestamp found in transaction data (unconfirmed?)");
    }
    Ok(())
}

fn block_detail(client: &ZcashClient) -> Result<()> {
    print!("Enter block height or hash: ");
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let block_id = input.trim();
    let block = client.call("getblock", Some(serde_json::json!([block_id, 1])))?;
    println!("\nBlock Detail:\n");
    println!("{}", serde_json::to_string_pretty(&block)?);
    Ok(())
}

fn block_date(client: &ZcashClient) -> Result<()> {
    print!("Enter block height or hash: ");
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let block_id = input.trim();
    let block = client.call("getblock", Some(serde_json::json!([block_id, 1])))?;
    if let Some(ts) = block["time"].as_i64() {
        let dt: DateTime<Utc> = Utc.timestamp_opt(ts, 0).unwrap();
        println!("Block timestamp : {}", dt.to_rfc2822());
        println!("Height : {}", block["height"].as_i64().unwrap_or(0));
    } else {
        println!("No timestamp found");
    }
    Ok(())
}

fn peer_details(client: &ZcashClient) -> Result<()> {
    let peers = client.call("getpeerinfo", None)?;
    let count = peers.as_array().map(|a| a.len()).unwrap_or(0);
    println!("Connected peers: {}", count);
    println!("{}", serde_json::to_string_pretty(&peers)?);
    Ok(())
}

fn list_block_transactions(client: &ZcashClient) -> Result<()> {
    print!("Enter block height or hash: ");
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let block_id = input.trim();
    let block = client.call("getblock", Some(serde_json::json!([block_id, 1])))?;
    if let Some(txs) = block["tx"].as_array() {
        println!("Transactions in block ({} total):\n", txs.len());
        for (i, tx) in txs.iter().enumerate() {
            println!(" {:3}. {}", i + 1, tx.as_str().unwrap_or("???"));
        }
    }
    Ok(())
}
