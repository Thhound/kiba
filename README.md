<div align="center">

<img src="packaging/kiba.svg" width="96" height="96" alt="Kiba Logo" />

# Kiba · Harmonia

**Gerenciador de arquivos nativo para Linux construído em Rust + GPUI.**  
Rápido como um utilitário de terminal, aconchegante para usar por horas, com **0,0% de CPU em repouso**.

[![Versão](https://img.shields.io/badge/vers%C3%A3o-0.4.1--Harmonia-99ce83?style=flat-square)](CHANGELOG.md)
[![Rust](https://img.shields.io/badge/Rust-Edition%202024-e5af51?style=flat-square&logo=rust&logoColor=white)](Cargo.toml)
[![GPUI](https://img.shields.io/badge/UI-GPUI%200.3-629fe4?style=flat-square)](crates/kiba-app)
[![Linux](https://img.shields.io/badge/Linux-Wayland%20%26%20X11-b08bec?style=flat-square&logo=linux&logoColor=white)](packaging/install.sh)
[![Licença](https://img.shields.io/badge/licen%C3%A7a-MIT-70bc87?style=flat-square)](LICENSE)

<br />

<img src="docs/screenshots/hero-bosque.png" alt="Kiba Harmonia — tema Bosque em modo Galeria com miniaturas compostas, cores de pasta e painel de prévia" width="100%" />

</div>

---

## O Conceito

O **Kiba** nasceu de uma pergunta simples: *por que escolher entre a velocidade bruta de um gerenciador no terminal e o conforto visual de um aplicativo gráfico moderno?*

Em vez de clonar um ambiente específico, o Kiba reúne o que funciona de verdade nos clássicos do Linux sob uma identidade visual própria — **Harmonia**:

| Inspiração | O que o Kiba traz de melhor |
| --- | --- |
| **Yazi** | Navegação fluida pelo teclado (`j/k/h/l`, `gg/G`, `Espaço` para Quick Look, `/` para filtro) e painel de prévia assíncrono |
| **Dolphin** | Painel duplo (`F3`) com divisória redimensionável, abas por painel, ordenação natural (`nota-2` antes de `nota-10`) e filtro instantâneo |
| **Thunar** | Renomeação em lote poderosa (Regex, prefixo/sufixo, numeração, conversão de caixa) com prévia ao vivo e execução em duas fases |
| **Tana** | Arquitetura multi-crate orientada a desempenho, GPU acelerada em GPUI e monitoramento por `inotify` sem polling |
| **GNOME · Luciole · Ardia** | Espaçamento respirável, hierarquia tonal suave e zero poluição visual — evoluídos com **transições contínuas em degradê** nas quatro bordas do painel |

> Quer entender a fundo a filosofia visual, a matemática das transições bilineares nas quinas e a arquitetura de 0% de CPU ociosa? Leia a apresentação completa em **[docs/CONCEPT.md](docs/CONCEPT.md)**.

---

## Destaques da Interface

### Painel Duplo (`F3`) e Visualizações por Pasta

Alterne livremente entre **Detalhes (`Ctrl+1`)**, **Compacta (`Ctrl+2`)**, **Grade (`Ctrl+3`)** e **Galeria (`Ctrl+4`)** de forma independente em cada painel. O Kiba memoriza a visualização de cada pasta, suporta zoom independente de `32 px` a `384 px` (`Ctrl+Scroll`, `Ctrl++`/`-`, `Ctrl+0`) e gera mosaicos automáticos de até 4 imagens nas pastas no modo Galeria.

<img src="docs/screenshots/split-paperwhite.png" alt="Kiba em painel duplo F3 com tema Paperwhite — Detalhes à esquerda e Grade à direita" width="100%" />

### 30 Temas de Cores + Editor Integrado + 4 Estilos de Ícones Independentes

Troque a paleta de cores e o desenho dos ícones separadamente. Os **4 temas de ícones** — **Harmonia**, **Minimal**, **Pixel** e **Clássico** — combinam com todas as **30 paletas integradas** (incluindo *Bosque*, *Ácido*, *Paperwhite*, *Tokyo Night*, *Catppuccin*, *Gruvbox*, *Nord*, *Dracula*, *Rosé Pine*, *Kanagawa*, *Everforest*, *Memória*, *Café*, *Bambu* e mais) e com temas criados por você no editor visual (salvos como JSON compartilhável em `~/.config/kiba/themes/` com validação automática de contraste).

<table>
  <tr>
    <td width="50%">
      <img src="docs/screenshots/themes-picker.png" alt="Seletor de Aparência com 4 estilos de ícones e 30 temas" width="100%" />
      <p align="center"><sub>Seletor visual de ícones e temas (<code>kiba --themes</code>)</sub></p>
    </td>
    <td width="50%">
      <img src="docs/screenshots/dark-tokyonight.png" alt="Tema Tokyo Night com ícones Minimal e prévia de código Rust" width="100%" />
      <p align="center"><sub>Tokyo Night + ícones Minimal + prévia de código e tamanhos em paralelo</sub></p>
    </td>
  </tr>
</table>

### Recursos Essenciais do Dia a Dia

- **Barra lateral sob medida** — alterne entre **Arquivos** (com subdivisões personalizáveis, arraste para favoritar, renomear e reordenar) e **Árvore** tradicional do Linux.
- **Proteção contra acidentes no sistema** — diretórios sensíveis em `/` (`/boot`, `/etc`, `/usr`, `/bin`, `/sys`, `/proc`, `/dev`…) recebem destaque visual em vermelho; o Kiba bloqueia desmontagem/ejeção de discos de sistema em duas camadas (UI + revalidação ao vivo no `lsblk`), permitindo desmontar apenas volumes externos ou ISOs sob `/run/media`, `/media` e `/mnt`.
- **Operações seguras com Desfazer (`Ctrl+Z`)** — ao mover entre partições, o Kiba verifica o tamanho e o hash FNV-1a dos arquivos antes de remover a origem. A renomeação em lote usa duas fases e tenta reverter as mudanças em caso de falha.
- **Integração Linux completa** — montagem somente leitura e extração de **ISO**, extração/compactação de `.zip`, `.tar.zst`, `.tar.gz`, `.gz`, `.7z` e `.rar`, conexões **SSH/SFTP** gerenciáveis (adicionar, editar, remover e abrir no terminal), menu **Abrir com Wine** (`.exe`, `.msi`, `.bat`), Lixeira freedesktop.org e Recentes (XBEL).
- **Zero telemetria e zero dependência de perfil externo** — configuração própria em `~/.config/kiba/config.json` (`0600`) e binário de release com caminhos de compilação remapeados.

---

## Desempenho (10.000 arquivos no Wayland / Hyprland)

Medição ao vivo em pasta com **10.000 arquivos** (mediana de 3 rodadas em janela `~1884×1018`, processos filhos incluídos na memória PSS):

| Gerenciador | Abertura (mediana) | RAM (PSS) | CPU em repouso |
| --- | ---: | ---: | ---: |
| Tana | 125 ms | 53,3 MiB | 0,00% |
| **Kiba 0.4 (Galeria)** | **143 ms** | **62,7 MiB** | **0,00%** |
| **Kiba 0.4 (Detalhes)** | **143 ms** | **64,4 MiB** | **0,00%** |
| Dolphin | 124 ms *(598 ms a frio)* | 91,9 MiB | 0,00% |
| Thunar | 229 ms *(389 ms a frio)* | 93,0 MiB | 0,00% *(pico 2,0%)* |
| Yazi + Kitty | 109 ms | 138,9 MiB | 0,00% *(pico 0,4%)* |

> *O tempo de abertura mede até o primeiro mapeamento da janela no compositor. No núcleo (`kiba-core`), a listagem + ordenação natural de 100 arquivos leva ~0,11 ms (`114 µs`), e o monitoramento de diretórios bloqueia diretamente no `poll()` do kernel via `inotify` sem timers de polling.*

---

## Instalação

### Opção 1 · Pacote binário pré-compilado (Linux x86-64)

Baixe `kiba-0.4.1-linux-x86_64.tar.gz` na página de [Releases](https://github.com/Thhound/kiba/releases/latest), extraia e execute o instalador:

```sh
tar -xzf kiba-0.4.1-linux-x86_64.tar.gz
cd kiba-0.4.1-linux-x86_64
./install.sh
```

O instalador copia o binário para `~/.local/bin/kiba`, instala o ícone SVG e cria o atalho `.desktop` sem alterar seu gerenciador padrão atual. Garanta que `~/.local/bin` esteja no `PATH`.

> O pacote binário foi compilado no Arch Linux. Em distribuições com versões mais antigas de `glibc`, compile localmente com a opção abaixo.

### Opção 2 · Compilar a partir do código-fonte

**Requisitos de compilação:** Rust (edição 2024), Cargo, compilador C, `pkg-config`, bibliotecas de desenvolvimento do Wayland, X11, `xkbcommon`, `fontconfig` e driver gráfico compatível com GPUI (Vulkan).

<details>
<summary><strong>Dependências por distribuição</strong></summary>

**Arch Linux:**
```sh
sudo pacman -S --needed rust base-devel pkgconf wayland libxkbcommon fontconfig vulkan-icd-loader
```

**Ubuntu / Debian:**
```sh
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libxcb-shape0-dev libxcb-xfixes0-dev libfontconfig1-dev libfreetype-dev libvulkan-dev
```

**Fedora:**
```sh
sudo dnf install gcc pkgconf-pkg-config wayland-devel libxkbcommon-devel libxkbcommon-x11-devel libxcb-devel fontconfig-devel freetype-devel vulkan-loader-devel
```

</details>

```sh
./packaging/build.sh
./packaging/install.sh
kiba ~/Downloads
```

### Integrações opcionais em tempo de execução

| Recurso | Pacote recomendado |
| --- | --- |
| Compactação / extração (`.zip`, `.tar.*`, `.iso`, `.gz`, `.7z`, `.rar`) | `libarchive` (`bsdtar`), `gzip`, `p7zip`, `unrar` |
| Montagem de discos e ISOs | `udisks2` + agente Polkit na sessão gráfica |
| Montagem SFTP / SSH pela interface | `gvfs` (`gio`), `openssh` |
| Abrir `.exe`, `.msi`, `.bat` | `wine` |
| Área de transferência e apps padrão | `wl-clipboard` (Wayland) ou `xclip` (X11), `xdg-utils` |
| Fontes recomendadas | `Noto Sans` + uma fonte `Nerd Fonts Symbols` |

---

## Atalhos de Teclado

<details open>
<summary><strong>Referência rápida (GUI + Yazi/Vim)</strong></summary>

| Ação | Atalho |
| --- | --- |
| Detalhes / Compacta / Grade / Galeria | `Ctrl+1`, `Ctrl+2`, `Ctrl+3`, `Ctrl+4` |
| Zoom de miniaturas (por painel) / Restaurar | `Ctrl+Scroll`, `Ctrl++` / `Ctrl+-`, `Ctrl+0` |
| Painel duplo / Alternar painel ativo | `F3` / `Tab` |
| Nova aba / Fechar aba / Próxima / Anterior | `Ctrl+T` / `Ctrl+W` / `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Navegação estilo Vim/Yazi | `j`/`k`/`h`/`l`, `gg`/`G`, `~` (Início) |
| Voltar / Avançar / Subir pasta | `Alt+←`, `Alt+→`, `Alt+↑` ou `Backspace` |
| Prévia lateral / Prévia ampliada (Quick Look) | `Alt+P` (ou `i`) / `Espaço` |
| Paleta de comandos / Modo zen | `Ctrl+Shift+P` / `F11` |
| Barra de endereço / Filtro / Busca recursiva | `Ctrl+L` / `/` (ou `Ctrl+F`) / `Ctrl+Shift+F` |
| Alternar arquivos ocultos / Alternar tema | `Ctrl+H` (ou `.`) / `Alt+T` |
| Favoritar pasta atual | `Ctrl+D` |
| Copiar / Recortar / Colar / Desfazer | `Ctrl+C` (`y`) / `Ctrl+X` (`x`) / `Ctrl+V` (`p`) / `Ctrl+Z` |
| Renomear / Renomear em lote (seleção múltipla) | `F2` (`r`) / `Ctrl+R` |
| Novo arquivo / Nova pasta / Terminal aqui | `Ctrl+N` (`a`) / `Ctrl+Shift+N` / `F4` |
| Lixeira / Exclusão permanente / Propriedades | `Del` (`d`) / `Shift+Del` / `Alt+Enter` |

</details>

---

## Arquitetura do Workspace

```text
kiba/
├── crates/
│   ├── kiba-theme/    # 30 paletas tonais, geração de temas customizados e testes de contraste
│   ├── kiba-core/     # Listagem, ordenação natural, inotify (0% idle), cópia FNV-1a, bulk rename, arquivos, Lixeira e XBEL
│   ├── kiba-system/   # Config JSON (0600), lsblk/UDisks2 com trava de sistema, GVFS SFTP, Wine e clipboard
│   ├── kiba-ui/       # 4 conjuntos de ícones vetoriais/pixel, breadcrumbs, prévia e drag-and-drop
│   └── kiba-app/      # Interface GPUI, virtualização uniform_list, workers assíncronos e cache LRU de miniaturas
├── packaging/         # build.sh (remap de caminhos), install.sh, package.sh, kiba.desktop e kiba.svg
└── docs/              # Apresentação de conceito (CONCEPT.md) e capturas de tela
```

### Integração com o desktop a partir do código atual

Use `kiba --select "/pasta/um arquivo" "/pasta/outro"` para selecionar itens na abertura. Caminhos e URIs locais `file://` são aceitos. Os itens da mesma pasta abrem juntos.

Após compilar, `./packaging/install.sh --default` associa pastas ao Kiba e instala a ativação D-Bus de `org.freedesktop.FileManager1` para o usuário. O instalador avisa sobre serviços concorrentes e preserva um arquivo de serviço de outro aplicativo no destino. Um gerenciador que já controla o nome pode continuar atendendo até sair. Sem a opção, o instalador preserva o padrão.

O serviço aceita `ShowFolders` e `ShowItems`. A chamada `ShowItemProperties` retorna `NotSupported`. Após 30 segundos sem chamadas, o serviço encerra. As janelas continuam abertas.

### Desenvolvimento, Testes e Empacotamento

Os testes de integração usam `dbus-run-session` e `gdbus`. Para isolar os dados temporários e os diretórios XDG, execute

```sh
cargo fmt --all --check
(
  export TMPDIR="$(mktemp -d /tmp/kiba-test-XXXXXXXX)"
  export XDG_CONFIG_HOME="$TMPDIR/config" XDG_STATE_HOME="$TMPDIR/state" XDG_DATA_HOME="$TMPDIR/data"
  cargo test --workspace --locked
)
cargo run -p kiba-core --release --example bench

# Build de release reproduzível e geração dos tarballs + SHA256SUMS em dist/
./packaging/build.sh
./packaging/package.sh
```

---

## Licença

Distribuído sob a licença **MIT**. Veja [LICENSE](LICENSE) para detalhes.
