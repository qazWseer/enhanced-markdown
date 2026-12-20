// enhanced-markdown progressive enhancement (optional; page works without it).
// - copy buttons inside <codeblock>
// - mermaid diagrams rendered client-side (library loaded lazily from CDN)
// - math rendered with KaTeX auto-render (loaded lazily from CDN)
// For offline/desktop use, bundle the libraries locally and load them before
// this script; if `window.mermaid` / `window.renderMathInElement` already
// exist they are used as-is.
(function () {
  "use strict";

  function ready(fn) {
    if (document.readyState !== "loading") fn();
    else document.addEventListener("DOMContentLoaded", fn);
  }

  function loadScript(src) {
    return new Promise(function (resolve, reject) {
      var s = document.createElement("script");
      s.src = src;
      s.onload = resolve;
      s.onerror = reject;
      document.head.appendChild(s);
    });
  }

  function loadCss(href) {
    var l = document.createElement("link");
    l.rel = "stylesheet";
    l.href = href;
    document.head.appendChild(l);
  }

  ready(function () {
    // --- copy buttons ---------------------------------------------------
    document.querySelectorAll("[data-copy]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var code = btn.closest(".emd-codeblock");
        var text = code ? code.querySelector("code").textContent : "";
        function done() {
          var old = btn.textContent;
          btn.textContent = "Copied";
          setTimeout(function () { btn.textContent = old; }, 1500);
        }
        if (navigator.clipboard && navigator.clipboard.writeText) {
          navigator.clipboard.writeText(text).then(done, done);
        } else {
          done();
        }
      });
    });

    // --- tabs: keep aria-selected in sync (visuals are pure CSS) -------
    document.querySelectorAll(".emd-tabs").forEach(function (tabs) {
      function syncAll() {
        tabs.querySelectorAll(".emd-tab-label").forEach(function (label) {
          var input = document.getElementById(label.htmlFor);
          label.setAttribute("aria-selected", input && input.checked ? "true" : "false");
        });
      }
      tabs.querySelectorAll(".emd-tab-input").forEach(function (input) {
        input.addEventListener("change", syncAll);
      });
      syncAll();
    });

    // --- new-tag behaviours ---------------------------------------------
    function copyText(text, btn) {
      function done() {
        var label = btn.querySelector("[data-copy-label]");
        var old = label ? label.textContent : btn.textContent;
        if (label) label.textContent = "Скопировано";
        if (navigator.clipboard && navigator.clipboard.writeText) {
          navigator.clipboard.writeText(text).then(function () {
            setTimeout(function () { if (label) label.textContent = old; }, 1500);
          }, function () { if (label) label.textContent = old; });
        }
      }
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(done, done);
      } else {
        done();
      }
    }
    document.querySelectorAll("[data-copy-value]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        copyText(btn.getAttribute("data-copy-value") || "", btn);
      });
    });

    document.querySelectorAll("[data-blur-toggle]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var wrap = btn.closest(".emd-blur");
        if (!wrap) return;
        var revealed = wrap.classList.toggle("is-revealed");
        btn.setAttribute("aria-expanded", revealed ? "true" : "false");
        btn.textContent = revealed ? "Скрыть" : "Показать";
      });
    });

    var UNIT_FACTORS = { px: 1, rem: 16, em: 16, in: 96, cm: 96 / 2.54, mm: 96 / 25.4, pt: 96 / 72, "%": 1 };
    function trimNum(v, precision) {
      var s = v.toFixed(precision);
      if (s.indexOf(".") >= 0) s = s.replace(/0+$/, "").replace(/\.$/, "");
      return s.replace(".", ",");
    }
    document.querySelectorAll("[data-unit-value]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var value = parseFloat(btn.getAttribute("data-unit-value"));
        var from = btn.getAttribute("data-unit-from");
        var to = btn.getAttribute("data-unit-to");
        var precision = parseInt(btn.getAttribute("data-unit-precision") || "2", 10);
        var swapped = btn.getAttribute("data-unit-swapped") === "true";
        btn.setAttribute("data-unit-swapped", swapped ? "false" : "true");
        var a = swapped ? to : from;
        var b = swapped ? from : to;
        var baseValue = swapped ? value * (UNIT_FACTORS[to] / UNIT_FACTORS[from]) : value;
        var converted = baseValue * (UNIT_FACTORS[a] / UNIT_FACTORS[b]);
        btn.textContent = trimNum(converted, precision) + b;
      });
    });

    document.querySelectorAll("[data-rating]").forEach(function (el) {
      var max = parseInt(el.getAttribute("aria-valuemax") || "5", 10);
      function setRating(v) {
        v = Math.max(0, Math.min(max, v));
        el.setAttribute("aria-valuenow", v);
        el.setAttribute("aria-label", "Оценка " + v + " из " + max);
        var fill = el.querySelector(".emd-rating__fill");
        if (fill) fill.style.width = (v / max) * 100 + "%";
      }
      el.addEventListener("click", function (e) {
        var rect = el.getBoundingClientRect();
        var v = Math.round(((e.clientX - rect.left) / rect.width) * max * 2) / 2;
        setRating(v);
      });
      el.addEventListener("keydown", function (e) {
        var cur = parseFloat(el.getAttribute("aria-valuenow") || "0");
        if (e.key === "ArrowRight" || e.key === "ArrowUp") { setRating(cur + 0.5); e.preventDefault(); }
        if (e.key === "ArrowLeft" || e.key === "ArrowDown") { setRating(cur - 0.5); e.preventDefault(); }
      });
    });

    if ("IntersectionObserver" in window) {
      var counterObserver = new IntersectionObserver(function (entries) {
        entries.forEach(function (entry) {
          if (!entry.isIntersecting) return;
          counterObserver.unobserve(entry.target);
          var el = entry.target;
          var from = parseFloat(el.getAttribute("data-from") || "0");
          var to = parseFloat(el.getAttribute("data-to") || "0");
          var duration = parseInt(el.getAttribute("data-duration") || "1200", 10);
          var decimals = parseInt(el.getAttribute("data-decimals") || "0", 10);
          var out = el.querySelector(".emd-counter__value");
          if (!out) return;
          var reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
          if (reduced || duration <= 0) { out.textContent = trimNum(to, decimals); return; }
          var start = null;
          function frame(ts) {
            if (!start) start = ts;
            var p = Math.min(1, (ts - start) / duration);
            out.textContent = trimNum(from + (to - from) * p, decimals);
            if (p < 1) requestAnimationFrame(frame);
          }
          requestAnimationFrame(frame);
        });
      }, { threshold: 0.35 });
      document.querySelectorAll("[data-counter]").forEach(function (el) { counterObserver.observe(el); });
    }

    function fmtClock(total) {
      total = Math.max(0, Math.floor(total));
      var h = Math.floor(total / 3600), m = Math.floor((total % 3600) / 60), s = total % 60;
      var mm = h > 0 ? String(m).padStart(2, "0") : String(m);
      return (h > 0 ? h + ":" : "") + mm + ":" + String(s).padStart(2, "0");
    }
    document.querySelectorAll("[data-timer]").forEach(function (el) {
      var mode = el.getAttribute("data-mode") || "countdown";
      var total = parseInt(el.getAttribute("data-seconds") || "0", 10);
      var timeEl = el.querySelector(".emd-timer__time");
      var toggleBtn = el.querySelector("[data-timer-action='toggle']");
      var interval = null, left = total, elapsed = 0;
      function show() { if (timeEl) timeEl.textContent = fmtClock(mode === "stopwatch" ? elapsed : left); }
      function stop() { if (interval) { clearInterval(interval); interval = null; } if (toggleBtn) toggleBtn.textContent = "Старт"; }
      el.querySelectorAll("[data-timer-action]").forEach(function (btn) {
        btn.addEventListener("click", function () {
          if (btn.getAttribute("data-timer-action") === "reset") {
            stop(); left = total; elapsed = 0; el.classList.remove("is-done"); show(); return;
          }
          if (interval) { stop(); return; }
          toggleBtn.textContent = "Пауза";
          interval = setInterval(function () {
            if (mode === "stopwatch") { elapsed += 1; }
            else { left -= 1; if (left <= 0) { left = 0; el.classList.add("is-done"); stop(); } }
            show();
          }, 1000);
        });
      });
      show();
    });

    var lightbox = null;
    document.querySelectorAll("[data-lightbox]").forEach(function (link) {
      link.addEventListener("click", function (e) {
        e.preventDefault();
        if (!lightbox) {
          lightbox = document.createElement("dialog");
          lightbox.className = "emd-lightbox";
          lightbox.innerHTML = "<button type='button' class='emd-lightbox__close'>Закрыть</button><img alt=''>";
          lightbox.addEventListener("click", function (ev) { if (ev.target === lightbox) lightbox.close(); });
          lightbox.querySelector(".emd-lightbox__close").addEventListener("click", function () { lightbox.close(); });
          document.body.appendChild(lightbox);
        }
        var img = lightbox.querySelector("img");
        img.src = link.href;
        var inside = link.querySelector("img");
        img.alt = inside ? inside.alt : "";
        if (!lightbox.open) lightbox.showModal();
      });
    });

    document.querySelectorAll("[data-ba-range]").forEach(function (range) {
      range.addEventListener("input", function () {
        var fig = range.closest("[data-before-after]");
        if (fig) fig.style.setProperty("--emd-ba-pos", range.value + "%");
      });
    });

    document.querySelectorAll("[data-playlist-track]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var wrap = btn.closest(".emd-playlist");
        var audio = wrap && wrap.querySelector("audio");
        if (!audio) return;
        audio.src = btn.getAttribute("data-src");
        wrap.querySelectorAll("[data-playlist-track]").forEach(function (b) { b.classList.toggle("is-active", b === btn); });
        if (audio.play) audio.play().catch(function () {});
      });
    });

    document.querySelectorAll(".emd-video-chapters").forEach(function (wrap) {
      var video = wrap.querySelector("video");
      var buttons = Array.prototype.slice.call(wrap.querySelectorAll("[data-seek-seconds]"));
      buttons.forEach(function (btn) {
        btn.addEventListener("click", function () {
          if (!video) return;
          video.currentTime = parseFloat(btn.getAttribute("data-seek-seconds") || "0");
          if (video.play) video.play().catch(function () {});
        });
      });
      if (video) {
        video.addEventListener("timeupdate", function () {
          var current = -1;
          buttons.forEach(function (btn, i) {
            if (video.currentTime >= parseFloat(btn.getAttribute("data-seek-seconds") || "0")) current = i;
          });
          buttons.forEach(function (btn, i) { btn.classList.toggle("is-current", i === current); });
        });
      }
    });

    document.querySelectorAll("[data-quiz-check]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var form = btn.closest("[data-quiz]");
        if (!form) return;
        var total = 0, correct = 0;
        form.querySelectorAll(".emd-quiz__question").forEach(function (q) {
          total += 1;
          var expected = (q.getAttribute("data-answer") || "").split("|").filter(Boolean).sort();
          var chosen = [];
          q.querySelectorAll("input:checked").forEach(function (input) { chosen.push(input.value); });
          chosen.sort();
          var ok = expected.length === chosen.length && expected.every(function (v, i) { return v === chosen[i]; });
          q.classList.toggle("is-correct", ok);
          q.classList.toggle("is-wrong", !ok);
          if (ok) correct += 1;
          var ex = q.querySelector(".emd-quiz__explain");
          if (ex) ex.hidden = false;
        });
        var score = form.querySelector(".emd-quiz__score");
        if (score) score.textContent = "Верно: " + correct + " из " + total;
      });
    });

    document.querySelectorAll("[data-flashcard]").forEach(function (card) {
      card.addEventListener("click", function () {
        var pressed = card.getAttribute("aria-pressed") === "true";
        card.setAttribute("aria-pressed", pressed ? "false" : "true");
      });
    });

    document.querySelectorAll("[data-fill-check]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var wrap = btn.closest("[data-fillblank]");
        if (!wrap) return;
        var total = 0, correct = 0;
        wrap.querySelectorAll(".emd-blank").forEach(function (input) {
          total += 1;
          var answers = (input.getAttribute("data-answers") || "").split("|").map(function (s) { return s.trim().toLowerCase(); });
          var ok = answers.indexOf(input.value.trim().toLowerCase()) >= 0;
          input.classList.toggle("is-correct", ok);
          input.classList.toggle("is-wrong", !ok);
          if (ok) correct += 1;
        });
        var score = wrap.querySelector(".emd-fillblank__score");
        if (score) score.textContent = "Верно: " + correct + " из " + total;
      });
    });

    document.querySelectorAll("[data-checklist]").forEach(function (wrap) {
      function update() {
        var boxes = Array.prototype.slice.call(wrap.querySelectorAll("[data-checklist-item]"));
        var done = boxes.filter(function (b) { return b.checked; }).length;
        var pct = boxes.length ? Math.round((done / boxes.length) * 100) : 0;
        var bar = wrap.querySelector(".emd-checklist__progress");
        if (bar) { bar.setAttribute("aria-valuenow", pct); bar.querySelector("span").style.width = pct + "%"; }
        var count = wrap.querySelector(".emd-checklist__count");
        if (count) count.textContent = done + " из " + boxes.length + " готово";
        wrap.dispatchEvent(new CustomEvent("emd-checklist-change", { bubbles: true, detail: { done: done, total: boxes.length } }));
      }
      wrap.addEventListener("change", update);
    });

    document.querySelectorAll("[data-poll]").forEach(function (wrap) {
      var pollId = wrap.getAttribute("data-poll-id") || "";
      var storageKey = "emd-poll-" + pollId;
      function renderResults(selected) {
        var inputs = Array.prototype.slice.call(wrap.querySelectorAll(".emd-poll__option input"));
        var counts = inputs.map(function (input) {
          return parseInt(input.getAttribute("data-votes") || "0", 10) + (selected.indexOf(input.value) >= 0 ? 1 : 0);
        });
        var total = counts.reduce(function (a, b) { return a + b; }, 0);
        wrap.querySelectorAll(".emd-poll__row").forEach(function (row, i) {
          var pct = total ? Math.round((counts[i] / total) * 100) : 0;
          row.querySelector(".emd-poll__bar > span").style.width = pct + "%";
          row.querySelector(".emd-poll__row-count").textContent = counts[i] + " (" + pct + "%)";
        });
        wrap.querySelector(".emd-poll__results").hidden = false;
      }
      try {
        var saved = JSON.parse(localStorage.getItem(storageKey) || "[]");
        wrap.querySelectorAll(".emd-poll__option input").forEach(function (input) {
          input.checked = saved.indexOf(input.value) >= 0;
        });
        if (saved.length) renderResults(saved);
      } catch (e) { /* private mode: vote just won't persist */ }
      var voteBtn = wrap.querySelector("[data-poll-vote]");
      if (voteBtn) {
        voteBtn.addEventListener("click", function () {
          var selected = [];
          wrap.querySelectorAll(".emd-poll__option input:checked").forEach(function (input) { selected.push(input.value); });
          try { localStorage.setItem(storageKey, JSON.stringify(selected)); } catch (e) {}
          renderResults(selected);
          var status = wrap.querySelector(".emd-poll__status");
          if (status) status.textContent = "Ваш голос учтён на этом устройстве.";
        });
      }
    });

    document.querySelectorAll("[data-dialog-target]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var dlg = document.getElementById(btn.getAttribute("data-dialog-target"));
        if (dlg && !dlg.open && dlg.showModal) dlg.showModal();
      });
    });

    document.querySelectorAll("[data-csv]").forEach(function (wrap) {
      var search = wrap.querySelector("[data-csv-search]");
      if (search) {
        search.addEventListener("input", function () {
          var q = search.value.toLowerCase();
          wrap.querySelectorAll("tbody tr").forEach(function (row) {
            row.style.display = row.textContent.toLowerCase().indexOf(q) >= 0 ? "" : "none";
          });
        });
      }
      var lastCol = -1, asc = true;
      wrap.querySelectorAll("th[data-csv-sort]").forEach(function (th, idx) {
        th.addEventListener("click", function () {
          asc = lastCol !== idx ? true : !asc;
          lastCol = idx;
          var tbody = wrap.querySelector("tbody");
          var rows = Array.prototype.slice.call(tbody.querySelectorAll("tr"));
          rows.sort(function (a, b) {
            var av = a.children[idx] ? a.children[idx].textContent.trim() : "";
            var bv = b.children[idx] ? b.children[idx].textContent.trim() : "";
            var an = parseFloat(av.replace(",", ".")), bn = parseFloat(bv.replace(",", "."));
            var cmp = !isNaN(an) && !isNaN(bn) ? an - bn : av.localeCompare(bv, "ru");
            return asc ? cmp : -cmp;
          });
          rows.forEach(function (row) { tbody.appendChild(row); });
        });
      });
    });

    document.querySelectorAll("[data-recipe]").forEach(function (wrap) {
      var input = wrap.querySelector("[data-recipe-servings]");
      if (!input) return;
      input.addEventListener("input", function () {
        var baseServings = parseFloat(wrap.getAttribute("data-base-servings") || "1") || 1;
        var servings = parseFloat(input.value) || baseServings;
        wrap.querySelectorAll("[data-base-amount]").forEach(function (el) {
          var base = parseFloat(el.getAttribute("data-base-amount") || "0");
          el.textContent = trimNum(base * servings / baseServings, 2);
        });
      });
    });

    var progressBar = document.querySelector("[data-reading-progress]");
    var backTop = document.querySelector("[data-backtotop]");
    function onScrollPage() {
      var doc = document.documentElement;
      var max = doc.scrollHeight - window.innerHeight;
      var pct = max > 0 ? (window.scrollY / max) * 100 : 0;
      if (progressBar) progressBar.style.width = pct + "%";
      if (backTop) {
        var threshold = parseInt(backTop.getAttribute("data-threshold") || "600", 10);
        backTop.classList.toggle("is-visible", window.scrollY > threshold);
      }
    }
    window.addEventListener("scroll", onScrollPage, { passive: true });
    onScrollPage();
    if (backTop) {
      backTop.addEventListener("click", function () {
        var reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
        window.scrollTo({ top: 0, behavior: reduced ? "auto" : "smooth" });
      });
    }

    // --- <run>: execute code from the page ------------------------------
    var pyodidePromise = null;
    function runOutputText(root, text, isError) {
      var out = root.querySelector("[data-run-output]");
      if (!out) return;
      out.hidden = false;
      out.textContent = text;
      out.classList.toggle("is-error", !!isError);
    }
    async function runPythonCode(root, code) {
      runOutputText(root, "Загружаю Pyodide (нужен интернет)…");
      if (!window.loadPyodide) {
        await loadScript("https://cdn.jsdelivr.net/pyodide/v0.27.0/full/pyodide.js");
      }
      if (!pyodidePromise) {
        pyodidePromise = window.loadPyodide({
          indexURL: "https://cdn.jsdelivr.net/pyodide/v0.27.0/full/",
        });
      }
      var pyodide = await pyodidePromise;
      var buffer = "";
      pyodide.setStdout({ batched: function (s) { buffer += s + "\n"; } });
      pyodide.setStderr({ batched: function (s) { buffer += s + "\n"; } });
      await pyodide.runPythonAsync(code);
      runOutputText(root, buffer.trim() ? buffer.replace(/\n$/, "") : "(код выполнен без вывода)");
    }
    async function runRustCode(root, code) {
      runOutputText(root, "Отправляю код на play.rust-lang.org…");
      var resp = await fetch("https://play.rust-lang.org/execute", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          channel: "stable",
          mode: "debug",
          edition: "2021",
          crateType: "bin",
          tests: false,
          code: code,
          backtrace: false,
        }),
      });
      if (!resp.ok) throw new Error("Rust Playground ответил HTTP " + resp.status);
      var data = await resp.json();
      var text = [data.stdout, data.stderr].filter(Boolean).join("\n").trim();
      runOutputText(root, text || "(код выполнен без вывода)", !data.success);
    }
    function runJsCode(root, code, frame) {
      if (!frame) return;
      var out = root.querySelector("[data-run-output]");
      if (out) out.hidden = true;
      frame.hidden = false;
      var runtime = [
        "var __lines=[];",
        "function __fmt(v){ if(typeof v==='string') return v; try{ var s=JSON.stringify(v,null,2); return s===undefined?String(v):s; }catch(e){ return String(v); } }",
        "function __render(){ var pre=document.querySelector('pre'); if(!pre){ pre=document.createElement('pre'); document.body.appendChild(pre); } pre.textContent = __lines.length ? __lines.join('\\n') : '(код выполнен без вывода)'; }",
        "['log','info','warn','error'].forEach(function(k){ console[k]=function(){ var a=[]; for(var i=0;i<arguments.length;i++) a.push(__fmt(arguments[i])); __lines.push(a.join(' ')); __render(); }; });",
        "window.addEventListener('error',function(e){ __lines.push('Ошибка: '+(e.message||e.error||e)); __render(); });",
        "try {",
      ].join("\n");
      var safeCode = code.replace(/<\/script/gi, "<\\/script");
      var after = "\n} catch(e){ __lines.push('Ошибка: ' + ((e && e.stack) || e)); }\n__render();\n";
      frame.srcdoc =
        "<!doctype html><meta charset=\"utf-8\">" +
        "<style>body{font-family:ui-monospace,Consolas,monospace;margin:.75rem}</style>" +
        "<script>\n" + runtime + "\n(function(){\n" + safeCode + "\n})();\n" + after + "<\\/script>";
    }
    document.querySelectorAll("[data-run]").forEach(function (root) {
      var lang = root.getAttribute("data-lang") || "js";
      var codeEl = root.querySelector(".emd-run__code code") || root.querySelector("code");
      var code = codeEl ? codeEl.textContent : "";
      var frame = root.querySelector(".emd-run__frame");
      async function run() {
        try {
          if (lang === "html") {
            if (frame) { frame.hidden = false; frame.srcdoc = code; }
            var out = root.querySelector("[data-run-output]");
            if (out) out.hidden = true;
          } else if (lang === "python") {
            await runPythonCode(root, code);
          } else if (lang === "rust") {
            await runRustCode(root, code);
          } else {
            runJsCode(root, code, frame);
          }
        } catch (e) {
          runOutputText(root, "Ошибка запуска: " + ((e && e.message) || String(e)), true);
        }
      }
      var btn = root.querySelector("[data-run-button]");
      if (btn) btn.addEventListener("click", run);
      if (root.getAttribute("data-auto") === "true") run();
    });

    // --- mermaid ---------------------------------------------------------
    var mermaidNodes = document.querySelectorAll(".mermaid");
    if (mermaidNodes.length) {
      var startMermaid = function () {
        try {
          window.mermaid.initialize({ startOnLoad: false });
          window.mermaid.run({ querySelector: ".mermaid" });
        } catch (e) { /* leave source visible */ }
      };
      if (window.mermaid) {
        startMermaid();
      } else {
        loadScript("https://cdn.jsdelivr.net/npm/mermaid@10/dist/mermaid.min.js")
          .then(startMermaid)
          .catch(function () { /* offline: source stays visible */ });
      }
    }

    // --- math (KaTeX auto-render) ---------------------------------------
    var mathNodes = document.querySelectorAll(".emd-math");
    if (mathNodes.length) {
      var renderMath = function () {
        if (!window.renderMathInElement) return;
        try {
          window.renderMathInElement(document.body, {
            delimiters: [
              { left: "$$", right: "$$", display: true },
              { left: "\\(", right: "\\)", display: false },
              { left: "\\[", right: "\\]", display: true }
            ],
            throwOnError: false
          });
        } catch (e) { /* leave TeX source visible */ }
      };
      if (window.renderMathInElement) {
        renderMath();
      } else {
        var base = "https://cdn.jsdelivr.net/npm/katex@0.16/dist/";
        loadCss(base + "katex.min.css");
        loadScript(base + "katex.min.js")
          .then(function () { return loadScript(base + "contrib/auto-render.min.js"); })
          .then(renderMath)
          .catch(function () { /* offline: TeX source stays visible */ });
      }
    }
  });
})();
