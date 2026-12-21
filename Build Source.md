## Quick start
 
1. Download the matching builds from the [Releases page](https://github.com/yoncodes/enigma/releases):
 
   - `gameserver`
   - `sdkserver`
   - `muipserver` (optional gm panel)
 
2. Extract the archives into the same folder.
 
3. Download [sonetto-data](https://gitlab.com/yoncodes/sonetto-data). Copy its `excel2json` folder into `data` beside `gameserver`:
 
```text
data/excel2json
```
 
Use a matching data snapshot that includes the exported `explore_map.json` table.
 
4. Download [sonetto-patch](https://github.com/yoncodes/sonetto-patch), then place `launcher.exe` and `sonetto.dll` in the game folder.
 
5. Start the servers:
 
```text
sdkserver
gameserver
muipserver
```
 
6. Run the game through `launcher.exe`.
 
---
 
## Building from source
 
1. git clone https://github.com/yoncodes/enigma.git
 
2. Install Rust: [https://rust-lang.org/tools/install](https://rust-lang.org/tools/install)
 
3. create a data folder inside whatever folder you'll use to hold the gameserver.exe
 
4. git clone https://gitlab.com/yoncodes/sonetto-data.git
 
5. Copy `sonetto-data/excel2json` to `data/excel2json`, including the exported `explore_map.json` table.
 
6. cargo build --release -p gameserver -p sdkserver -p muipserver
 
The executables are written to `target/release/`. Copy `common/Config.toml` beside them as `config.toml`.
 
7. copy the files to the folder you created earlier
 
8. launch each file 
