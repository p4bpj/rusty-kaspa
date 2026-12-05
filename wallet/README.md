
# Rusty Kaspa Core Wallet

## Prerequisites

Latest versions of tools:
* rust 1.88.0+
* wasm-pack 0.12.1+ https://rustwasm.github.io/wasm-pack/installer/
* basic-http-server `cargo install basic-http-server`
(alternatively you can use your favorite flavor of http server, just make sure to match the ports in this example)

Both WASM and Native applications are built from the same Rust codebase, so they are identical in their functionality.

## Starting WASM wallet
```
cd wasm
./build-web
cd web
basic-http-server
```
Access the web interface at http://localhost:4000 (`4000` is the default basic-http-server port)

## Starting Native Wallet

```
cd native
cargo run
```
Type `help` for additional help or `exit` to quit the application.

## Basic Operations

(this section will be updated later, it is intended for development)

After starting the wallet shell (native or WASM) and starting a local rusty-kaspa Kaspad node (with `--testnet` and `--utxoindex`), you should perform the following actions:
```
network testnet
server localhost
connect
create
```

- `network` configures the network type (testnet or mainnet), this also helps the system determine default RPC ports
- `server` configures the server address for wRPC Borsh connection
- `connect [<address>]` connects to the given server (`network` and `server` are used to determine the desirable connection endpoint if the address is not specified)
- `create` without arguments (on a new installation) will create a local wallet

At the end, you will get a mnemonic;  preserve that in case you need to reset the wallet storage at a later date.

If receiving a lot of transactions, you can use `mute` and `track <type>` commands to mute and toggle specific types of notifications.

Please use `help` to get a complete list of commands.

## KIP-22 P2SH-P2PKH Accounts

KIP-22 keeps a 32-byte x-only public key out of the locking script until the first spend. It does this by placing `<P> OP_CHECKSIG` in a redeem script and paying to the Blake2b-256 hash of that script. No node upgrade or consensus change is required to receive these payments.

The wallet account kind is `kaspa-bip32-p2sh-p2pkh`. It uses the BIP44 account path `m/22'/111111'/<account>'`; receive addresses use branch `/0` and change addresses use branch `/1`. The coin type is `111111'` on both mainnet and testnet.

### Create an account with the Rust API

After opening a wallet and storing a mnemonic or private key data item, create the account with its `PrvKeyDataId`:

```rust
use kaspa_wallet_core::api::WalletApi;
use kaspa_wallet_core::wallet::args::AccountCreateArgs;

let account = wallet
    .clone()
    .accounts_create(
        wallet_secret,
        AccountCreateArgs::new_bip32_p2sh(
            prv_key_data_id,
            payment_secret,
            Some("KIP-22".to_string()),
            Some(0),
        ),
    )
    .await?;

let receive_address = account.receive_address.expect("account has a receive address");
println!("Receive at {receive_address}");
```

`wallet_secret`, `prv_key_data_id`, and `payment_secret` are the same wallet credentials used by other BIP32 accounts. Use `None` for `payment_secret` when the mnemonic has no BIP39 passphrase.

### Create an account with the WASM API

Pass the following request to `accountsCreate` after the mnemonic key data has been added to the wallet:

```javascript
const account = await wallet.accountsCreate({
  walletSecret,
  type: "kaspa-bip32-p2sh-p2pkh",
  accountName: "KIP-22",
  accountIndex: 0,
  prvKeyDataId,
  paymentSecret,
});

console.log(`Receive at ${account.receiveAddress}`);
```

To watch an existing KIP-22 account without its private key, create a `kaspa-bip32-watch-p2sh-p2pkh` account with the account-level xpub derived at `m/22'/111111'/<account>'`:

```javascript
const watchAccount = await wallet.accountsCreate({
  walletSecret,
  type: "kaspa-bip32-watch-p2sh-p2pkh",
  accountName: "KIP-22 watch-only",
  xpubKeys: [accountXpub],
});
```

Watch-only accounts can derive receive and change addresses, but cannot sign spends. When restoring a mnemonic, use the wallet's `AccountsDiscoveryKind::Bip44P2sh` discovery kind to scan the KIP-22 account sequence. To scan a known account index for existing funds, call `accountsImport` with the same request fields as `accountsCreate`:

```javascript
const importedAccount = await wallet.accountsImport({
  walletSecret,
  type: "kaspa-bip32-p2sh-p2pkh",
  accountName: "KIP-22",
  accountIndex: 0,
  prvKeyDataId,
  paymentSecret,
});
```

The native Rust equivalent is `WalletApi::accounts_import` with `AccountCreateArgs::new_bip32_p2sh`.

### Receive and spend

Share the returned receive address like any other Kaspa address. The wallet derives subsequent receive and change addresses from the account paths above. Send funds from the account with the wallet's regular transaction-generation and send APIs; the signer adds the KIP-22 redeem script to the input automatically.

The public key remains hidden in an unspent output, but a normal spend reveals it in the transaction. Avoid reusing addresses and avoid exposing the account xpub when possible. KIP-22 reduces public-key exposure before spending; it does not make a spent key post-quantum secure.

The returned account descriptor includes the `p2sh-p2pkh` script type, derivation path, and account xpubs. Preserve it when setting up a watch-only account. Use the existing encrypted `walletExport` backup for a full wallet backup; the account descriptor does not contain private keys.
