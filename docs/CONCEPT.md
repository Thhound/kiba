# Kiba · Apresentação de Conceito (Harmonia)

Este documento apresenta a visão de produto, os princípios de design visual e as decisões de engenharia por trás do **Kiba 0.4.0 — Harmonia**.

---

## 1. Visão e Propósito

Gerenciadores de arquivos no Linux costumam cair em dois extremos:

1. **Utilitários ultrarrápidos no terminal** (como o Yazi), excelentes no fluxo de teclado, mas limitados na visualização rica de imagens, arrastar-e-soltar gráfico e descoberta visual.
2. **Gerenciadores gráficos tradicionais** (como Dolphin e Thunar), repletos de recursos, porém mais pesados em memória, presos a toolkits de desktop específicos (Qt/GTK) e visualmente divididos por caixas e bordas rígidas.

O **Kiba** propõe um terceiro caminho: um aplicativo nativo em **Rust + GPUI**, acelerado por GPU em Wayland e X11, independente de ambiente de desktop, que une ergonomia híbrida (teclado Vim/Yazi + atalhos gráficos familiares) a uma estética própria, calma e coerente.

---

## 2. Identidade Visual · Harmonia

A evolução estética do Kiba (do tema original *Ácido* até a versão *Harmonia*) foi guiada por três princípios:

### Continuidade em vez de caixas truncadas
Em interfaces convencionais, barras laterais, cabeçalhos, listas e prévias são separados por linhas de 1 px ou cartões retangulares recortados. No Kiba, toda a moldura estrutural compartilha a superfície `surface` enquanto a área de arquivos vive sobre `bg`.

Entre essas duas camadas, o Kiba aplica **degradês contínuos nos 4 lados**:
- `16 px` na transição lateral (barra lateral ↔ painel ↔ prévia)
- `14 px` na transição bilateral do modo dividido (`F3`)
- `14 px` no topo e no rodapé (`surface → transparente`), mantendo os itens dentro desse recuo vertical para nunca tingir nomes ou ícones

Nas interseções das quinas, o gradiente horizontal `(1 - u)·S + u·B` composto com o gradiente vertical de alfa `(1 - v)` produz a mistura bilinear exata:

```text
C(u, v) = (1 - u·v)·surface + (u·v)·bg
```

Isso garante continuidade `C⁰` em todas as quatro fronteiras de cada quina — sem cortes bruscos, sem blur pesado e sem consumo extra de CPU. Ao interagir com o divisor redimensionável, o degradê permanece intacto e apenas um filete central arredondado de `2 px` aparece como guia tátil.

### Conforto visual e teoria das cores
- **30 paletas integradas** organizadas em superfícies tonais com contraste verificado automaticamente em testes unitários (`kiba-theme`), cobrindo desde o padrão orgânico **Bosque** e o legado **Ácido** até clássicos da comunidade (*Tokyo Night*, *Catppuccin*, *Gruvbox*, *Nord*, *Dracula*, *Rosé Pine*, *Kanagawa*, *Everforest*, *Solarized*) e modos claros confortáveis (*Paperwhite*, *Linho*, *Matcha*, *Manga*).
- **Personalização aberta por arquivo**: temas criados no editor visual viram arquivos JSON em `~/.config/kiba/themes/`, validados contra baixo contraste (`>= 3.0:1`) antes de salvar e prontos para compartilhar sem recompilar.

### Ícones independentes da paleta
Mudar apenas as cores mantendo um único estilo de ícone faz a interface parecer engessada. Por isso, o Kiba desacopla o estilo de ícones da paleta de cores, oferecendo **4 famílias desenhadas nativamente**:
- **Harmonia** — formas suaves em camadas com identidade própria
- **Minimal** — contornos finos e geométricos
- **Pixel** — sprites 12×12 retrô validados em teste unitário
- **Clássico** — desenho estrutural direto para quem prefere máxima familiaridade

---

## 3. Segurança e Engenharia de 0,0% de CPU Ociosa

### Zero `std::fs` na thread de interface
Toda leitura de diretório, busca recursiva, cálculo de tamanho de pastas, decodificação de miniaturas e operação de arquivo acontece fora da thread de UI:
- **Listas virtualizadas** com `uniform_list` sobre `Arc<Vec<VisibleRow>>` (clonagem `O(1)` mesmo em pastas com 10.000+ arquivos).
- **Miniaturas assíncronas** com limite de 3 decodificações simultâneas, proteção contra image bombs (`max_alloc = 128 MiB`, `16384×16384`), rotação EXIF automática e cache LRU limitado a 256 entradas com descarte explícito na GPU (`cx.drop_image`).
- **Monitoramento `inotify` puro (`kiba-core/src/watch.rs`)** dormindo em `libc::poll` com pipe de despertar — **0,00% de CPU em repouso** e atualização instantânea com coalescência de 85 ms para rajadas de escrita.

### Proteção contra perda de dados
- **Discos de sistema intocáveis**: a autorização de desmontagem reconsulta a topologia ao vivo via `lsblk -J --tree` antes de invocar `udisksctl`, falhando fechado para qualquer volume fora de `/run/media`, `/media` e `/mnt` ou que compartilhe disco com partições de sistema.
- **Movimentação entre sistemas de arquivos verificada**: quando `rename` retorna `EXDEV`, o Kiba copia para um staging oculto, valida tamanho e hash **FNV-1a 64-bit** de cada arquivo e alvo de cada symlink, faz commit atômico e **só então** remove a origem.
- **Renomeação em lote em duas fases**: `origem → temporário → destino`, suportando ciclos (`a ↔ b`) com detecção prévia de conflitos, rollback automático em falhas e `Ctrl+Z` completo.
- **Privacidade por padrão**: nenhuma importação automática de outros aplicativos, configuração com permissão `0600` e compilação de release com `--remap-path-prefix` verificada automaticamente no empacotamento.
