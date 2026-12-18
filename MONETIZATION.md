# Monetization — csvq

## English

**Who pays:** analysts, accountants and operations staff who receive CSV exports every day (especially Korean users fighting CP949 files from Excel and ERP systems), data engineers who want a quick look without starting Python, and support teams who triage customer data files.

**Model:** free CLI (view, stats, SQL, charts) + paid **csvq Pro** (one-time license) sold on Gumroad or itch.io; a Windows build could later go to the Microsoft Store. Optional GitHub Sponsors for the free CLI. A team/site license could be offered once there is demand.

**Suggested price:** USD 15–25 one-time for Pro; team license priced per seat or per site. Store and payment fees differ by platform and must be checked before setting the final price.

**Pro ideas:**
1. Multi-file SQL: `JOIN` across several CSV/Excel files, plus `.xlsx` input and output.
2. Large-file mode: streaming stats and queries for multi-gigabyte files, with a progress bar.
3. Desktop GUI (or richer TUI) with filters, saved queries, column profiling report export (HTML/PDF), and one-click "fix encoding and save as UTF-8".

**To do before launch (your steps):**
- [ ] Try csvq on real exports you work with (Excel CP949, UTF-16 "Unicode text", ERP CSVs) and note any detection misses.
- [ ] Decide which features stay free and which become Pro; write the Pro license terms.
- [ ] Create the Gumroad / itch.io product page with screenshots or a short GIF of the viewer and a query.
- [ ] Check each platform's current fees, tax handling and payout rules.
- [ ] Build signed release binaries for Windows, macOS and Linux.
- [ ] Prepare a Korean-language landing text aimed at Excel users.

## 한국어

**누가 돈을 내나요:** 매일 CSV 내보내기 파일을 받는 분석가, 회계 담당자, 운영 담당자(특히 Excel이나 ERP에서 나온 CP949 파일과 씨름하는 한국 사용자), Python을 띄우지 않고 빠르게 데이터를 보고 싶은 데이터 엔지니어, 고객 데이터 파일을 확인하는 지원팀이에요.

**모델:** 무료 CLI(뷰어, 통계, SQL, 차트) + 유료 **csvq Pro**(일회성 라이선스)를 Gumroad나 itch.io에서 판매하고, Windows 빌드는 나중에 Microsoft Store에도 올릴 수 있어요. 무료 CLI는 GitHub Sponsors로 후원을 받을 수 있어요. 수요가 생기면 팀/사이트 라이선스도 제공할 수 있어요.

**권장 가격:** Pro 일회성 15–25달러 정도, 팀 라이선스는 사용자 수나 사이트 단위로 책정해요. 스토어와 결제 수수료는 플랫폼마다 다르니 최종 가격을 정하기 전에 꼭 확인해야 해요.

**Pro 아이디어:**
1. 여러 파일 SQL: 여러 CSV/Excel 파일 사이의 `JOIN`, `.xlsx` 입력과 출력.
2. 대용량 모드: 수 GB 파일을 스트리밍으로 통계·질의하고 진행 표시줄을 보여 주는 기능.
3. 필터, 저장된 질의, 열 프로파일 보고서 내보내기(HTML/PDF), "인코딩 고쳐서 UTF-8로 저장" 원클릭 기능이 있는 데스크톱 GUI(또는 더 풍부한 TUI).

**출시 전 할 일 (직접 하실 단계):**
- [ ] 실제로 다루는 내보내기 파일(Excel CP949, UTF-16 "유니코드 텍스트", ERP CSV)로 csvq를 시험하고 감지가 틀리는 경우를 기록하세요.
- [ ] 무료로 둘 기능과 Pro 기능을 정하고 Pro 라이선스 약관을 작성하세요.
- [ ] 뷰어와 질의 화면의 스크린샷이나 짧은 GIF를 넣어 Gumroad / itch.io 상품 페이지를 만드세요.
- [ ] 각 플랫폼의 현재 수수료, 세금 처리, 정산 규칙을 확인하세요.
- [ ] Windows, macOS, Linux용 서명된 릴리스 바이너리를 빌드하세요.
- [ ] Excel 사용자를 대상으로 한 한국어 소개 문구를 준비하세요.
