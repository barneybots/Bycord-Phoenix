# Bycord para o Discord Phoenix

**Seu Discord, do seu jeito, agora no cliente novo.** O Phoenix é o Discord nativo, feito em Rust. Este repositório é a versão do Bycord que roda nele. A do Discord clássico mora em [barneybots/Bycord](https://github.com/barneybots/Bycord).

> ⚠️ Client mods violam os Termos de Serviço do Discord. Use por sua conta e risco.

## Instalar

1. Baixe o [Bycord Installer](https://github.com/barneybots/Bycord-Installer/releases/latest) (Windows 10 ou 11, 64 bits).
2. Escolha o **Discord Phoenix** e clique em instalar.
3. No Discord, abra Configurações → **Bycord**. O idioma se troca ali mesmo, em **Language**.

É uma versão **beta**: o Phoenix muda com frequência, e uma atualização do Discord pode desligar partes do Bycord até sair uma versão nova. Ajuda em [discord.gg/eqp](https://discord.gg/eqp).

## O que muda em relação ao Equicord 2

- Marca, links e textos do Bycord.
- Telas, descrições e opções dos plugins em português, com seletor de idioma.
- Atualiza só por este repositório, e só instala um arquivo cujo sha256 bate com o publicado no GitHub.
- Não libera o Phoenix para contas que o Discord ainda não liberou. A tela de acesso do Discord continua como ela é.
- Configurações, temas e registro ficam em `%LOCALAPPDATA%\Bycord`, separados de um Equicord instalado.

Os nomes internos (`equicord`, `EQUICORD_HOME`, `equicord-loadcfg.bak`) ficaram iguais aos do projeto original, para receber as novidades dele sem conflito.

## Compilar

Precisa de [Git](https://git-scm.com/download), [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22.18 ou mais novo e [pnpm](https://pnpm.io).

```shell
pnpm --dir plugins install --frozen-lockfile
pnpm --dir plugins run bundle
cargo build --release --locked -p equicord-loader
```

O resultado é `target/release/equicord.dll`. Para testar com o instalador do Bycord sem publicar nada, aponte `BYCORD_PHOENIX_DLL` para esse arquivo antes de abrir o instalador.

O restante das receitas (Linux, macOS, testes) está no [README original](docs/README-EQUICORD.md).

## Créditos

É um fork do [Equicord 2](https://github.com/Equicord/Equicord-2), da equipe do Equicord, que por sua vez continua o trabalho do [Vencord](https://github.com/Vendicated/Vencord), de Vendicated e colaboradores. Quase tudo aqui foi escrito por eles, e cada plugin mantém os autores originais.

## Licença

GPL-3.0-or-later, a mesma do Equicord. Veja [LICENSE](LICENSE).
