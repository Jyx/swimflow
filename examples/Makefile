# Render every examples/**/*.diag, examples/**/*.seq, examples/**/*.tree,
# examples/**/*.bst, examples/**/*.tmap, examples/**/*.venn, examples/**/*.elr,
# examples/**/*.skey, examples/**/*.sbrst, examples/**/*.pie, examples/**/*.mfst,
# examples/**/*.gantt, examples/**/*.timing and examples/**/*.sm file.
#
# Normally invoked through the top-level Makefile:
#   make examples
#   make examples TYPE=html
#
# It can also be used directly:
#   make -C examples
#   make -C examples TYPE=png
#   make -C examples clean

TYPE ?= svg
SWIMFLOW ?= ../target/release/swimflow

SUPPORTED_TYPES := svg png pdf html
ifeq ($(filter $(TYPE),$(SUPPORTED_TYPES)),)
$(error TYPE must be one of: $(SUPPORTED_TYPES))
endif

DIAG_SOURCES := $(shell find . -type f -name '*.diag' -print | LC_ALL=C sort)
SEQ_SOURCES := $(shell find . -type f -name '*.seq' -print | LC_ALL=C sort)
TREE_SOURCES := $(shell find . -type f -name '*.tree' -print | LC_ALL=C sort)
BST_SOURCES := $(shell find . -type f -name '*.bst' -print | LC_ALL=C sort)
TMAP_SOURCES := $(shell find . -type f -name '*.tmap' -print | LC_ALL=C sort)
VENN_SOURCES := $(shell find . -type f -name '*.venn' -print | LC_ALL=C sort)
ELR_SOURCES := $(shell find . -type f -name '*.elr' -print | LC_ALL=C sort)
SKEY_SOURCES := $(shell find . -type f -name '*.skey' -print | LC_ALL=C sort)
SBRST_SOURCES := $(shell find . -type f -name '*.sbrst' -print | LC_ALL=C sort)
PIE_SOURCES := $(shell find . -type f -name '*.pie' -print | LC_ALL=C sort)
MFST_SOURCES := $(shell find . -type f -name '*.mfst' -print | LC_ALL=C sort)
GANTT_SOURCES := $(shell find . -type f -name '*.gantt' -print | LC_ALL=C sort)
TIMING_SOURCES := $(shell find . -type f -name '*.timing' -print | LC_ALL=C sort)
SM_SOURCES := $(shell find . -type f -name '*.sm' -print | LC_ALL=C sort)
SOURCES := $(DIAG_SOURCES) $(SEQ_SOURCES) $(TREE_SOURCES) $(BST_SOURCES) $(TMAP_SOURCES) \
	$(VENN_SOURCES) $(ELR_SOURCES) $(SKEY_SOURCES) $(SBRST_SOURCES) $(PIE_SOURCES) \
	$(MFST_SOURCES) $(GANTT_SOURCES) $(TIMING_SOURCES) $(SM_SOURCES)
OUTPUTS := $(DIAG_SOURCES:.diag=.$(TYPE)) $(SEQ_SOURCES:.seq=.$(TYPE)) \
	$(TREE_SOURCES:.tree=.$(TYPE)) $(BST_SOURCES:.bst=.$(TYPE)) $(TMAP_SOURCES:.tmap=.$(TYPE)) \
	$(VENN_SOURCES:.venn=.$(TYPE)) $(ELR_SOURCES:.elr=.$(TYPE)) \
	$(SKEY_SOURCES:.skey=.$(TYPE)) $(SBRST_SOURCES:.sbrst=.$(TYPE)) \
	$(PIE_SOURCES:.pie=.$(TYPE)) \
	$(MFST_SOURCES:.mfst=.$(TYPE)) $(GANTT_SOURCES:.gantt=.$(TYPE)) \
	$(TIMING_SOURCES:.timing=.$(TYPE)) $(SM_SOURCES:.sm=.$(TYPE))
# `clean` removes every output format, not only the one selected for this run.
GENERATED := $(foreach ext,svg png pdf html,\
	$(DIAG_SOURCES:.diag=.$(ext)) $(SEQ_SOURCES:.seq=.$(ext)) \
	$(TREE_SOURCES:.tree=.$(ext)) $(BST_SOURCES:.bst=.$(ext)) $(TMAP_SOURCES:.tmap=.$(ext)) \
	$(VENN_SOURCES:.venn=.$(ext)) $(ELR_SOURCES:.elr=.$(ext)) \
	$(SKEY_SOURCES:.skey=.$(ext)) $(SBRST_SOURCES:.sbrst=.$(ext)) \
	$(PIE_SOURCES:.pie=.$(ext)) \
	$(MFST_SOURCES:.mfst=.$(ext)) $(GANTT_SOURCES:.gantt=.$(ext)) \
	$(TIMING_SOURCES:.timing=.$(ext)) $(SM_SOURCES:.sm=.$(ext)))

.DEFAULT_GOAL := all
.PHONY: all clean list

all: $(OUTPUTS)

list:
	@printf '%s\n' $(SOURCES)

%.$(TYPE): %.diag
	$(SWIMFLOW) "$<" -f "$(TYPE)" -o "$@"

%.$(TYPE): %.seq
	$(SWIMFLOW) "$<" -f "$(TYPE)" -o "$@"

%.$(TYPE): %.tree
	$(SWIMFLOW) "$<" -f "$(TYPE)" -o "$@"

%.$(TYPE): %.bst
	$(SWIMFLOW) "$<" -f "$(TYPE)" -o "$@"

%.$(TYPE): %.tmap
	$(SWIMFLOW) "$<" -f "$(TYPE)" -o "$@"

%.$(TYPE): %.venn
	$(SWIMFLOW) "$<" -f "$(TYPE)" -o "$@"

%.$(TYPE): %.elr
	$(SWIMFLOW) "$<" -f "$(TYPE)" -o "$@"

%.$(TYPE): %.skey
	$(SWIMFLOW) "$<" -f "$(TYPE)" -o "$@"

%.$(TYPE): %.sbrst
	$(SWIMFLOW) "$<" -f "$(TYPE)" -o "$@"

%.$(TYPE): %.pie
	$(SWIMFLOW) "$<" -f "$(TYPE)" -o "$@"

%.$(TYPE): %.mfst
	$(SWIMFLOW) "$<" -f "$(TYPE)" -o "$@"

%.$(TYPE): %.gantt
	$(SWIMFLOW) "$<" -f "$(TYPE)" -o "$@"

%.$(TYPE): %.timing
	$(SWIMFLOW) "$<" -f "$(TYPE)" -o "$@"

%.$(TYPE): %.sm
	$(SWIMFLOW) "$<" -f "$(TYPE)" -o "$@"

clean:
	$(RM) $(GENERATED)
