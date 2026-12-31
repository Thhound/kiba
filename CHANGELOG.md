# Changelog

Todas as mudanças notáveis do **Kiba** são documentadas neste arquivo.

## [0.4.1] — Harmonia (2026-12-31)

- Movimentações entre dispositivos verificam conteúdo e metadados, sincronizam o destino e removem a origem item a item. O Kiba avisa quando publicou o destino, mas não conseguiu terminar a limpeza.
- Renomeações e movimentações usam `RENAME_NOREPLACE` quando disponível. Em sistemas de arquivos sem esse recurso, a verificação prévia ainda permite uma corrida com outras gravações.
- O Ctrl+Z mantém os itens pendentes em caso de erro. A Lixeira preserva o caminho dos links simbólicos. A renomeação em lote valida conflitos e tenta reverter operações interrompidas.
- O F2 permite navegar e editar nomes com acentos combinados e emojis. O Kiba registra falhas em um log rotativo e atualiza pastas remotas ao recuperar o foco.
- A opção `--select` agrupa itens por pasta. O atalho aceita várias URIs locais e o instalador oferece integração opcional com FileManager1.
- Volumes Btrfs aparecem uma vez por dispositivo, com prioridade para a raiz. Contribuição de @levigarciia no PR #1.

## [0.4.0] — Harmonia (2026-12-30)

### Identidade Visual e Temas
- **Nova identidade visual Harmonia** com transições contínuas em degradê nos 4 lados do painel central e quinas com mistura bilinear sem cortes bruscos.
- **4 temas de ícones independentes da paleta:** `Harmonia`, `Minimal`, `Pixel` e `Clássico`.
- **30 paletas de cores integradas** (incluindo *Bosque*, *Linho*, *Pôr do Sol*, *Neblina*, *Matcha*, *Cacau*, *Gruvbox*, *Nord*, *Dracula*, *Tokyo Night*, *Everforest*, *Rosé Pine*, *Kanagawa*, *Solarized*, *One Dark*, *Ayu*, *Monokai* e *Material Ocean*).
- **Editor visual de temas personalizados** salvo em `~/.config/kiba/themes/*.json` com validação de contraste e opção de exclusão.
- **Cores individuais por pasta**, modo **Galeria** (`Ctrl+4`) com mosaico de até 4 imagens por pasta e zoom independente por painel (`Ctrl+Scroll`, `Ctrl++`/`-`, `Ctrl+0`).
- **Barra lateral personalizável** com alternância **Arquivos / Árvore**, subdivisões criáveis/renomeáveis/reordenáveis, destaque vermelho para diretórios sensíveis em `/`, paleta de comandos (`Ctrl+Shift+P`) e modo zen (`F11`).

### Correções e Polimento
- Corrigido corte brusco no degradê nas quinas dos painéis e alinhamento subpixel de `sidebar_width` / `preview_width`.
- Corrigido indicador de hover/arraste dos divisores (lateral e `F3`) para um filete discreto de `2 px`, mantendo o degradê intacto.
- Corrigido ajuste de índice ao fechar abas anteriores à aba ativa, suporte a `Ctrl+Shift+Tab` e limpeza de foco de entrada ao clicar nos arquivos ou navegar.
- Corrigida altura da barra de filtro, cancelamento de campos no editor de temas, salvamento atômico de configuração/temas, proteção contra path traversal na Lixeira, limpeza de pasta vazia em extração com erro e leitura de dimensões JPEG com padding `0xFF 0xFF`.

## [0.3.0] (2026-12-30)
- Proteção em duas camadas impedindo desmontagem/ejeção de volumes do sistema (UI + revalidação `lsblk`).
- Rebranding estrutural combinando leveza do GNOME, Luciole e Ardia, seletor visual com 12 temas e novos ícones.

## [0.2.0] (2026-12-30)
- Preparação para distribuição pública: remoção de caminhos locais no binário (`--remap-path-prefix`), empacotamento automatizado com `SHA256SUMS` e isolamento de configuração.
- Visualizações em Detalhes, Compacta e Grade com miniaturas em segundo plano, divisória redimensionável no `F3`, edição/remoção de conexões SSH, suporte a `.gz` simples vs `.tar.gz`, menu Wine e montagem/extração de ISO.

## [0.1.0] (2026-12-30)
- Primeira versão do workspace multi-crate (`kiba-theme`, `kiba-core`, `kiba-system`, `kiba-ui`, `kiba-app`) em Rust + GPUI com tema *Ácido*, `inotify` de 0% CPU ociosa, cópia/movimentação verificada com FNV-1a, renomeação em lote e prévia assíncrona.
