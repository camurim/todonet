# NetTodo

Aplicação desktop nativa, leve e portátil (Linux e Windows) para gerenciamento de arquivos [`todo.txt`](https://github.com/todotxt/todo.txt), inspirada no software **To-Do List** utilizado por Angela Bennett no filme *The Net* (1995), com estética clássica **Windows 3.11**.

Compilada em **Rust** com [`eframe`/`egui`](https://github.com/emilk/egui), gera um **único binário executável autocontido** com fontes e ícone embutidos — pronto para rodar diretamente de um pendrive, sem dependências de runtime ou pastas externas.

---

## Principais Recursos

### Duas Visões Integradas (Menu `Window`)
1. **Cinematic View (`@NextActions`)** — *visão padrão fiel ao filme de 1995*:
   - Moldura chanfrada 3D estilo Windows 3.11, barra de título `"To-Do List"`, barra de menus retrô (`File`, `Options`, `Window`, `Help`) e área principal em azul royal (`#0022CC`) com barra de rolagem clássica.
   - Checkboxes desenhados manualmente: borda dupla cinza em alto relevo, preenchimento **vermelho sólido** para tarefas concluídas e **azul da janela** para pendentes.
   - Exibe exclusivamente tarefas com o contexto `@NextActions` (case-insensitive), utilizando a função de **Limpeza Cinematográfica (`CleanText`)** para mostrar apenas o texto natural da tarefa.
   - Exibe automaticamente a seção `SHOPPING LIST:` no rodapé para itens marcados com `@Shopping` ou `+Shopping`.

2. **Full GTD Matrix** — *produtividade completa no dia a dia*:
   - Abas e painel lateral retrô para filtrar por **Todas (`All`)**, **Projetos (`+`)**, **Contextos/Silos (`@`)** e **Prioridades (`(A)`–`(Z)`)**.
   - Badges coloridos retrô (paleta EGA/VGA) para prioridades, projetos, contextos e metadados `chave:valor` (ex.: `due:2026-12-01`).
   - Busca/filtro rápido em tempo real (`Ctrl+F`) e barra de status com contagem de tarefas.

### Motor `todo.txt` 100% Lossless
- **Preservação total de metadados:** marcar ou desmarcar uma tarefa atualiza o `todo.txt` imediatamente via escrita atômica, mantendo intactos prioridades `(A)`, datas de criação, projetos `+`, contextos `@`, tags `chave:valor`, linhas em branco e quebras de linha (`LF` ou `CRLF`).
- **Arquivamento padrão (`File -> Archive Done Tasks`):** move tarefas concluídas (`x `) para um `done.txt` no mesmo diretório do `todo.txt`.
- **Limpeza inteligente (`CleanText`):** remove marcadores `x`, datas de cabeçalho, prioridades, projetos, contextos e tags `chave:valor`, preservando URLs (`https://...`), horários (`20:30`) e e-mails.

---

## Localização Automática do `todo.txt`

Ao iniciar (quando nenhum arquivo é passado por linha de comando), o NetTodo procura o `todo.txt` na seguinte ordem de prioridade:

1. Variável de ambiente `TODO_FILE` (caminho direto para o arquivo).
2. Variável de ambiente `TODO_DIR` (procura `<TODO_DIR>/todo.txt`).
3. `todo.txt` no **mesmo diretório do executável** (*modo pendrive/portátil*).
4. Último arquivo aberto salvo em `config.ini` ao lado do executável.
5. Caso nenhum seja encontrado, utilize **`File -> Open todo.txt...`** — o caminho escolhido será salvo automaticamente em `config.ini`.

---

## Atalhos de Teclado

| Atalho | Ação |
| :--- | :--- |
| `Ctrl+N` | Abrir diálogo **New Task** (`Options -> New Task...`) |
| `Ctrl+F` | Focar a busca rápida (alterna para `Full GTD Matrix` se necessário) |
| `Ctrl+H` | Ocultar janela para a bandeja do sistema (`Window -> Hide to Tray`) |
| `F5` | Recarregar `todo.txt` do disco (`File -> Reload File`) |
| `Esc` | Fechar menus/diálogos ou limpar a busca |

---

## Bandeja do Sistema (System Tray) e Tiling WMs

O NetTodo exibe um ícone nativo na bandeja do sistema (via **StatusNotifierItem / D-Bus** no Linux — compatível com Waybar, Polybar, Sway, Hyprland, i3bar/snixembed, KDE e GNOME — e **Win32 Tray** no Windows):

- **Clique esquerdo no ícone:** alterna mostrar/ocultar a janela (`Visible(true/false)`, liberando o espaço no layout do tiling WM).
- **Clique direito no ícone:** menu rápido (*Show/Hide*, *Cinematic View*, *Full GTD Matrix*, *New Task*, *Reload*, *Quit*).
- **Iniciar minimizado na bandeja:** passe `--tray` ou `--minimized` (ideal para autostart em i3/Sway/Hyprland, ex.: `exec nettodo --tray`), ou habilite **`Options -> Start Minimized to Tray`** (salvo em `config.ini`).
- **Botão minimizar (`▼`):** por padrão oculta a janela para a bandeja (`Options -> Minimize Hides to Tray`).

---

## Uso Rápido

### Executar em desenvolvimento
```bash
# Abrir na Cinematic View (padrão)
cargo run -- todo.txt

# Abrir diretamente na Full GTD Matrix
cargo run -- --gtd todo.txt
```

### Executar os testes unitários
```bash
cargo test
```

---

## Compilação Portátil (Linux e Windows)

Todas as fontes (`assets/fonts/`) e o ícone (`assets/icon.png`) são embutidos no executável durante a compilação via `include_bytes!`. Os binários gerados em `dist/` não precisam de DLLs nem pastas auxiliares.

### Linux (e cross-compilation para Windows)
```bash
# Compilar binário portátil Linux -> dist/nettodo-linux-x64
./build.sh linux

# Cross-compilar binário portátil Windows -> dist/nettodo-windows-x64.exe
# Pré-requisito no Debian/Ubuntu: sudo apt-get install mingw-w64
./build.sh windows

# Compilar ambos (ou via Makefile)
./build.sh all
make linux
make windows
```

### Windows (PowerShell nativo)
```powershell
# Compilar binário portátil Windows com CRT estático -> dist\nettodo-windows-x64.exe
.\build.ps1
```

---

## Instalação (Usuário ou Sistema)

Além do modo portátil (pendrive), o projeto inclui scripts de instalação que copiam o executável, registram o ícone e criam o atalho no menu de aplicativos.

### Linux (`install.sh`)
```bash
# Nível do usuário (~/.local/bin, ~/.local/share/icons, ~/.local/share/applications)
./install.sh --user

# Nível do sistema (/usr/local/bin, /usr/local/share/icons, /usr/local/share/applications)
sudo ./install.sh --system

# Desinstalar
./install.sh --uninstall --user
sudo ./install.sh --uninstall --system
```
Atalhos equivalentes via `Makefile`: `make install-user`, `make install-system`, `make uninstall-user`, `make uninstall-system`.

### Windows (`install.ps1`)
```powershell
# Nível do usuário (%LOCALAPPDATA%\Programs\NetTodo + Menu Iniciar + PATH)
.\install.ps1 -Scope User

# Nível do sistema (Program Files + Menu Iniciar para todos + PATH — requer Admin)
.\install.ps1 -Scope System -DesktopShortcut

# Desinstalar
.\install.ps1 -Scope User -Uninstall
.\install.ps1 -Scope System -Uninstall
```

---

## Estrutura do Projeto

```text
.
├── assets/
│   ├── fonts/                 # Fontes retrô embutidas no binário
│   ├── icon.png               # Ícone da janela (embutido)
│   └── icon.ico               # Ícone multi-resolução para Windows
├── src/
│   ├── config.rs              # Leitura e gravação de config.ini
│   ├── date.rs                # Validação estrita YYYY-MM-DD e data atual (sem deps)
│   ├── lib.rs                 # Exportação dos módulos
│   ├── locator.rs             # Descoberta automática de todo.txt
│   ├── main.rs                # Ponto de entrada e configuração do viewport/ícone
│   ├── parser.rs              # Parser todo.txt, CleanText e toggle lossless
│   ├── storage.rs             # Leitura, escrita atômica, add_task e archive_done_tasks
│   └── ui/mod.rs              # Interface Win 3.11 (Cinematic View + Full GTD Matrix)
├── tests/
│   └── core_tests.rs          # Testes unitários e de persistência em disco
├── .cargo/config.toml         # Flags de linkagem estática para Windows
├── build.sh / build.ps1       # Scripts de build portátil
├── Makefile                   # Atalhos de build e testes
├── Cargo.toml
└── todo.txt                   # Arquivo de exemplo para testes
```
