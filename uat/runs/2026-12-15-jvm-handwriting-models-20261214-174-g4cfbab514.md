# 2026-12-15-jvm-handwriting-models-20261214-174-g4cfbab514

- 跑法：`uat/tools/uat.py jvm`（JUnit 结果：app/build/test-results/testDebugUnitTest, app/build/test-results/testDebugUnitTestAt29, lib/ime-core/build/test-results/test, lib/ime-eval/build/test-results/uatTest, lib/keyboard-scene/build/test-results/jvmTest）；共 1285 条：通过 1285

| 编号 | 结果 | 测试 |
|---|---|---|
| AX-13 | 通过 | KeyHandwritingUatTest.notInAPasswordFieldNorEnglishNorQuickInputNorWhileTalkBackExplores 0.2 s |
| AX-14 | 通过 | ShiftKeyNameTest.theShiftKeyIsNamedOnItsCapAndToAScreenReader 0.0 s |
| AX-16 | 通过 | CandidateMenuUatTest.talkBackReadsTheLineTheRowsAndTheWayBackAndIsTakenToWhatOpened 0.1 s；CardNavTest.aWordOpensItsCharactersAndComesBack 0.0 s；WordCardTest.spoken 0.0 s |
| AX-17 | 通过 | RareCharsTouchTest.aLongPressWithNoFingerIsNoDrag 0.2 s；RareCharsTouchTest.newLettersAreAtTheirTop 0.1 s；RareCharsPageUatTest.thePageHoldsBackAndLetsThrough 0.3 s |
| AX-18 | 通过 | HandwritingUatTest.theCandidateBarsButtonIsLitWhileHandwritingIsOnAndTurnsItOff 0.2 s；ToolButtonNodeTest.aButtonNamedForItsStateIsNoCheckableNode 4.2 s |
| AX-20 | 通过 | FilterBarUatTest.theBarsKeysFilterByToneStrokeAndLoneCharactersThePageStaying 0.1 s |
| AX-21 | 通过 | GroupCardTest.a card read body then strip, the next card after this strip 0.0 s；FoldCardTest.the title row is one button saying the summary and whether it is open 0.0 s；ChoiceCardTest.the body is one node read as a radio button named by the keyboard 0.0 s；RareCharsCardsUatTest.theCardsAndTheLettersAreReadOut 0.2 s |
| AX-22 | 通过 | ClipboardFavoritesUatTest.tabsCardsAndTheirActionsAreRead 0.1 s |
| AX-23 | 通过 | ScrollColumnMenuTest.aSceneRemadeLeavesTalkBacksActionsAsTheyWere 0.1 s；ScrollColumnMenuTest.talkBackDoesTheMenusThreeThings 0.1 s |
| AX-24 | 通过 | NumberColumnTest.theLockIsShownOn返回AndThePadsKeysKept 0.1 s |
| EN-01 | 通过 | OtherInputMethodsUatTest.englishTheWordTypedIsFirst 0.1 s |
| EN-02 | 通过 | OtherInputMethodsUatTest.englishSpaceCorrectsAMisspellingASpaceAfterIt 0.1 s |
| EN-03 | 通过 | EnglishUatTest.theApostropheAdded 0.4 s |
| EN-04 | 通过 | WordsPagesUatTest.anEnglishWordNoLongerCorrectedIsMarkedAndCorrectedAgainOnATap 0.0 s；OtherInputMethodsUatTest.englishBackspaceRightAfterACorrectionUndoesItForGoodUntilRestored 0.1 s |
| EN-06 | 通过 | EnglishUatTest.aMarkTakesTheSpaceAfterIt 0.2 s |
| EN-07 | 通过 | EnglishUatTest.twoSpacesAFullStop 0.2 s |
| EN-08 | 通过 | EnglishUatTest.theNextWordPredicted 0.1 s |
| EN-09 | 通过 | EnglishCapsUatTest.aSentencesFirstLetterIsACapital 0.0 s |
| EN-10 | 通过 | EnglishCapsUatTest.anAddressFieldGetsNoCapitals 0.0 s |
| EN-11 | 通过 | EnglishUatTest.aCorrectionTappedBackIntoAndUndoneIsNotMadeAgain 0.4 s |
| EN-12 | 通过 | EnglishUatTest.aWordAddedIsNotCorrected 0.2 s |
| EN-13 | 通过 | EnglishUatTest.anEmailFieldNeitherSuggestsNorCorrects 0.1 s |
| EN-14 | 通过 | EnglishUatTest.aFieldAskingNoSuggestionsGetsWordsAsAnyOther 0.2 s |
| EN-15 | 通过 | EnglishUatTest.suggestionsTurnedOff 0.1 s |
| EN-19 | 通过 | KeyboardFieldsUatTest.aNoSuggestionsFieldAndSuggestionsOffStillGlide 0.0 s；EnglishUatTest.aGlideInANoSuggestionsFieldAndWithSuggestionsOffTypesTheWord 0.8 s |
| EN-21 | 通过 | EnglishCapsUatTest.aGlideTakesShiftWhereTheFieldAsksACapitalOrItIsPressed 0.1 s；EnglishUatTest.aGlideTakesShiftAWordsOwnCapitalAndI 0.6 s |
| EN-26 | 通过 | WordsPagesUatTest.anEnglishWordNoLongerCorrectedIsMarkedAndCorrectedAgainOnATap 0.0 s；EnglishUatTest.theWordAsTypedPickedCountsAsACorrectionTakenBack 0.1 s |
| EN-27 | 通过 | EnglishUatTest.aWordBlockedIsNoLongerCompletedNorCorrectedTo 0.2 s |
| EN-28 | 通过 | EnglishBlockOffersTest.theNineKeysFirstWordCanBeBlocked 0.0 s；EnglishBlockOffersTest.aGlidesOtherBlockedLeavesTheRestToPick 0.0 s；EnglishBlockOffersTest.aGlidesCommittedWordIsNotBlocked 0.0 s |
| EN-29 | 通过 | CandidateMenuUatTest.noReadingLineWhereTheEngineHasNoCard 0.1 s；EnginesWordCardTest.noHanCharacterNoCard 0.0 s |
| EN-30 | 通过 | EnglishTouchTest.whereAKeyWasTappedSaysWhetherItWasTheOneBeside 0.0 s；EnglishTouchTest.aNameTypedWithAKeyBesideIsCorrectedByWhereItWasTapped 0.0 s |
| EN-31 | 通过 | NeighbourTouchTest.englishsNineKeysDigitsGoWithTheirPlace 0.1 s；EnglishNineKeysTest.aDigitTappedAtTheEdgeOfTheNextIsReadAsThatOneToo 0.0 s；EnglishUatTest.aNineKeyTappedAtTheEdgeOfTheNextIsReadAsIt 0.4 s |
| EN-36 | 通过 | CapabilityFlagsTest.onlyAPasswordAUrlOrAnEmailKeepsWordHintsOut 0.4 s；NineKeysTapUatTest.aFieldsFlagsDecideMultiTapOrSpelling 0.2 s |
| EN-41 | 通过 | CapabilityFlagsTest.onlyAPasswordAUrlOrAnEmailKeepsWordHintsOut 0.4 s |
| EN-42 | 通过 | EnglishCapsUatTest.everyFieldButACodeOneStartsASentenceWithACapitalWhateverItAsks 0.2 s |
| EN-43 | 通过 | EnglishUatTest.autoSpaceOffLeavesThePickAndTheMarkBare 0.2 s |
| GD-01 | 通过 | SetupPagesTest.theSystemStepsReadAsTheOtherPages 0.1 s；SetupPagesTest.everyPagesHeadingIsTheIconAndTheTitle 0.2 s；SetupActivityTest.theGuidesPagesInOrder 0.0 s；SetupActivityTest.backIsThePreviousPageAndOnTheFirstItLeaves 0.0 s；SetupActivityTest.theGuidesEndSeesTheIntroAndGoesHome 0.0 s |
| GD-02 | 通过 | SetupActivityTest.theInputMethodPageWritesWhatIsTickedInTheirOrder 0.1 s；SetupActivityTest.theSchemeAndTheKeyboardTappedStayChecked 0.0 s；ImPicksTest.numberedInTheOrderTickedAndMovedUpWhenOneIsTakenOff 0.0 s；ImPicksTest.thoseThisPageDoesNotListStayInTheirOrderAfter 0.0 s |
| GD-03 | 通过 | SetupActivityTest.pinyinsKeyboardIsWrittenAndThePageAgainUnchangedWritesNothing 0.1 s；ImPicksTest.takenAsTheyAreNothingIsWritten 0.0 s；ImPicksTest.onlyTheSchemeOrOnlyTheKeyboardWhenOnlyItChanged 0.0 s |
| GD-04 | 通过 | SetupActivityTest.noneTickedWritesNothingAndSaysSo 0.0 s；ImPicksTest.noneTickedChangesNothing 0.0 s |
| GD-05 | 通过 | GuideClassifyTest.aNewInstallTakesTheGuideAndHasSeenThisVersion 0.0 s；GuideClassifyTest.judgedOnceWhatAppearsLaterChangesNothing 2.5 s |
| GD-06 | 通过 | SetupActivityTest.aRotationAndAProcessDeathKeepThePageAndTheTicks 0.1 s；SetupActivityTest.aFeaturePageResumedOnIsLandedOnOnceTheInputMethodsAreRead 0.0 s；GuidePolicyTest.goingOnWhereItWasLeft 0.0 s |
| GD-07 | 通过 | SetupActivityTest.theListChangedMeanwhileIsReadAgainWhenUntouched 0.2 s；GuidePolicyTest.goingOnWhereItWasLeft 0.0 s |
| GD-08 | 通过 | SetupActivityTest.theListChangedMeanwhileIsReadAgainWhenUntouched 0.2 s |
| GD-09 | 通过 | SetupPagesTest.theTextPackImportedIsSaidOnce 0.1 s；SetupActivityTest.importResultsLeftBeforeThePackPageStay 0.0 s |
| GD-10 | 通过 | MainActivityGuideTest.thePackGateLeftByBackDoesNotComeBack 0.3 s；GuidePolicyTest.eachEntry 0.0 s；GuidePolicyTest.leftByBackOnTheFirstPageFromThePackGateItIsNotShownAgain 0.0 s |
| GD-11 | 通过 | MainActivityGuideTest.aKeyboardsPageOpensNothingAndTheLauncherAfterDoes 0.0 s；MainActivityGuideTest.aFileNotOpenedIsTheLaunchersOpening 0.0 s；GuidePolicyTest.eachEntry 0.0 s |
| GD-12 | 通过 | GuideClassifyTest.anyOfThreeSignsIsAnUpgrade 0.0 s；GuideFeatureTest.anIntroKeepsOnlyItsPagesForTheUser 0.0 s |
| GD-13 | 通过 | MainActivityGuideTest.anEngineAnsweringLateOpensTheIntrosOverTheHomePageOnly 0.1 s；SetupActivityTest.anIntroAfterTheStepsIsSeenOnItsFirstPageAndNeverAtOnce 0.0 s；SetupActivityTest.anIntroWithTheStepsAndEnabledStartsOnSelect 0.1 s；SetupActivityTest.aVersionFromAboutShowsEveryPageAndMarksNothing 0.0 s；SetupActivityTest.aVersionFromAboutHasEachKeyboardsPage 0.0 s；SetupActivityTest.anIntrosRowNamesEachPageItOpens 0.0 s；GuidePolicyTest.neverAgain 0.0 s |
| GD-14 | 通过 | GuideClassifyTest.anyOfThreeSignsIsAnUpgrade 0.0 s；GuideClassifyTest.anUpgradeStaysOneWhenItsIntrosAreSeen 0.0 s |
| GD-15 | 通过 | GuideClassifyTest.clearedDataIsANewInstall 0.0 s；GuideStateTest.whatHadData 0.0 s |
| GD-16 | 通过 | GuideClassifyTest.directBootWritesNothingAndTheUnlockedStartJudges 0.0 s |
| GD-18 | 通过 | SetupActivityTest.theReaderHearsThePageItsCountAndEachTicksPlace 0.0 s |
| GD-19 | 通过 | SetupActivityTest.theSchemeAndTheKeyboardTappedStayChecked 0.0 s |
| GD-20 | 通过 | SetupPagesTest.theSelectPageOpensTheSystemsKeyboardSettings 0.0 s |
| HK-02 | 通过 | HardwareKeyUatTest.keysGoToTheEngineAndTheTouchKeyboardGoes 0.0 s；HardwareKeysUatTest.spaceCommitsTheFirstADigitPicksByNumber 0.2 s |
| HK-04 | 通过 | HardwareKeyUatTest.enterAndEscapeGoToTheEngine 0.0 s |
| HK-05 | 通过 | HardwareKeyUatTest.backspaceGoesToTheEngine 0.0 s |
| HK-06 | 通过 | HardwareKeysUatTest.minusAndEqualTurnThePagesWhileTyping 0.1 s |
| HK-07 | 通过 | HardwareKeysUatTest.minusAfterACommitIsTheMark 0.2 s |
| HK-08 | 通过 | HardwareKeysUatTest.pageDownAndPageUpTurnThePages 0.1 s |
| HK-09 | 通过 | HardwareKeyUatTest.aShiftTapSwitchesChineseAndEnglish 0.0 s |
| HK-10 | 通过 | HardwareKeyUatTest.shiftWhileTypingSwitchesToEnglish 0.0 s |
| HK-11 | 通过 | HardwareKeyUatTest.shiftHeldTypesCapitalsAndSwitchesNothing 0.0 s |
| HK-12 | 通过 | HardwareKeyUatTest.ctrlSpaceSwitchesAndTypesNoSpace 0.0 s |
| HK-13 | 通过 | HardwareKeyUatTest.shiftBackFromEnglishIsWubiNotPinyin 0.0 s |
| HK-15 | 通过 | HardwareKeyUatTest.shiftThenCtrlToo 0.0 s |
| HK-16 | 通过 | HardwareKeyUatTest.ctrlCAndCtrlVAreForTheApp 0.0 s |
| HK-20 | 通过 | HardwareKeyUatTest.nineKeysTypedOnAndBack 0.0 s |
| HK-21 | 通过 | HardwareKeysUatTest.returnPutsTheWrittenInThenGoesToTheApp 0.1 s |
| HK-23 | 通过 | HardwareKeysUatTest.englishTypesTheKeysAsPressed 0.1 s |
| HK-25 | 通过 | HardwareKeyUatTest.noCandidatesWindowKeepsTheTouchKeyboard 0.0 s |
| HK-25a | 通过 | HardwareKeyUatTest.shortcutsOffSwitchNothing 0.1 s |
| HK-26 | 通过 | HardwareKeyUatTest.theCandidatesWindowStandsUp 0.1 s |
| HK-27 | 通过 | HardwareKeyUatTest.unpluggedTheTouchKeyboardComesBack 0.0 s |
| HK-28 | 通过 | HardwareKeyUatTest.landscapeSplitBack 0.0 s |
| HK-30 | 通过 | HardwareKeyUatTest.aCursorReportWithTheWindowGoneShowsNoTouchWindow 0.0 s |
| HK-31 | 通过 | HardwareKeyUatTest.shiftDeleteForgetsTheHighlightedOnceHeld 0.0 s |
| HK-32 | 通过 | HardwareKeyUatTest.aQuickShiftDeleteIsNoShiftTap 0.0 s |
| HK-34 | 通过 | HardwareKeysUatTest.thePageSizeSetIsTheWindowsPage 0.1 s |
| HK-38 | 通过 | QuickPhraseTest.superGraveAndSuperSemicolonTriggerOnPressOnly 0.0 s |
| HK-46 | 通过 | HardwareKeyUatTest.theCodeInTheFieldIsNotInTheFloatingWindowToo 0.1 s |
| HK-47 | 通过 | HardwareKeyUatTest.theFloatingWindowsCardsAreOneColumn 0.1 s；CardNavTest.twoColumnsForACardDockedInLandscapeAlone 0.0 s |
| HK-48 | 通过 | HardwareKeysUatTest.aHardwareKeyPutsTheWrittenInThenTypes 0.1 s |
| HK-49 | 通过 | HostCoreShuangpinCapitalTest.luan17sHardwareShiftUStartsThePartsUnderCapsLockItIsTheApps 0.0 s |
| HK-50 | 通过 | CandidatesReadOnUatTest.aDigitOnTheSecondPageTakesTheWordShown 0.6 s |
| HW-01 | 通过 | HandwritingUatTest.theKeyboardWithHandwritingOn 0.1 s |
| HW-02 | 通过 | HandwritingUatTest.whileWritingTheReadingIsOfferedAndThePauseWipesThePad 0.0 s；HostCasesUatTest.aCharacterWrittenIsShownAsTypedWithItsReadings 0.1 s |
| HW-03 | 通过 | HandwritingEngineUatTest.spaceCommitsTheSentenceWritten 0.2 s |
| HW-04 | 通过 | HandwritingEngineUatTest.aCharacterWrittenAfterCorrectsTheOneBefore 0.2 s |
| HW-05 | 通过 | HandwritingEngineUatTest.aCandidatePickedPutsInTheSentenceEndingWithIt 0.3 s |
| HW-06 | 通过 | KeyHandwritingUatTest.backspaceTimesThePauseAgain 0.1 s；HandwritingUatTest.backspaceTakesTheLastStrokeBack 0.0 s |
| HW-07 | 通过 | HandwritingEngineUatTest.backspaceTakesTheUnwrittenCharacterThenTheText 0.1 s |
| HW-08 | 通过 | HandwritingEngineUatTest.punctuationPutsTheSentenceInFirst 0.2 s |
| HW-09 | 通过 | HostCasesUatTest.aCharacterNotCommittedIsPutInWhenTheKeyboardGoes 0.1 s |
| HW-10 | 通过 | HandwritingEngineUatTest.aSpaceThenPredictions 0.2 s |
| HW-11 | 通过 | HandwritingEngineUatTest.returnPutsInWithoutPredictions 0.3 s |
| HW-12 | 通过 | HandwritingUatTest.aShortAndALongPause 0.3 s |
| HW-14 | 通过 | HandwritingEngineUatTest.aCharacterPickedRanksUpTwiceFirst 0.2 s |
| HW-16 | 通过 | HandwritingUatTest.aPasswordIsTypedOnAndHandwritingComesBackAfter 0.1 s |
| HW-19 | 通过 | HandwritingUatTest.handwritingsMenuHasNoPinAndItsNoticeIsOverTheCandidates 0.1 s；KeyboardHalvesUatTest.handwritingsMenuHasNoPinItsBlockUndoneAndForgettingReordersAtOnce 0.2 s |
| HW-23 | 通过 | HandwritingEngineUatTest.aCharacterDeletedRightAwayIsNotUsed 0.2 s |
| HW-25 | 通过 | HostCasesUatTest.aTapInTheFieldPutsTheWrittenInAsItIs 0.1 s；HostCasesUatTest.aTapElsewhereInTheFieldPutsTheWrittenInAtTheNewCursor 0.1 s |
| HW-26 | 通过 | HandwritingEngineUatTest.aCharacterNotYetInIsShownTraditionalAtTheToggle 0.2 s |
| HW-27 | 通过 | CandidateReadingsUatTest.handwritingPortrait 0.5 s；CandidateReadingsUatTest.handwritingLandscape 0.3 s；EnginesHandwritingReadingsTest.aWrittenCharacterShowsItsReadingsTheWordsFirst 0.0 s；EnginesHandwritingReadingsTest.turnedOnWhatIsWrittenStaysAndIsReadAgain 0.0 s；HandwritingEngineUatTest.theCandidatesLeaveOutACharactersOwnNeutralTone 0.8 s |
| HW-29 | 通过 | HandwritingUatTest.aHeldCharactersCardThenItsButtonsAndTheMenu 0.1 s；HandwritingUatTest.theCardInLandscapeIsTwoColumns 0.1 s；HandwritingUatTest.theCardOnTheFloatingKeyboardIsOneColumn 0.1 s；HandwritingUatTest.aCardLeavesOutWhatIsNotKnownAndScrollsItsReadings 0.1 s；CharReadingsTest.theCardListsTheDictionariesNeutralTonesTooAfterTheRest 0.0 s；EnginesHandwritingReadingsTest.theCardOfAWrittenCharacterOrOneLookedUp 0.0 s；EnginesHandwritingReadingsTest.aCardOnTheSecondPageIsOfItsCharacter 0.0 s；HandwritingEngineUatTest.aCardsWordsAreADictionarys 0.4 s；HandwritingEngineUatTest.aCardsStrokeOrderIsTheMainlands 2.0 s；HandwritingEngineUatTest.aCardsTurningStrokesEachTheirShape 4.0 s；HandwritingEngineUatTest.theStandardsExamplesEachTheirTurningStroke 16.8 s |
| HW-30 | 通过 | HandwritingUatTest.copyPutsTheCharacterAloneOnTheClipboardAndCommitIsATap 0.1 s |
| HW-31 | 通过 | HandwritingEngineUatTest.theLastCharacterWrittenIsBlockedFromTheKeyboard 0.2 s |
| HW-32 | 通过 | KeyHandwritingUatTest.aStrokeOnTheLettersIsReadAsTheInputMethodsHandwritingNoKeyPressed 0.1 s；KeyHandwritingUatTest.aShortSwipeIsAStrokeNotTheKeysCorner 0.1 s |
| HW-34 | 通过 | KeyHandwritingUatTest.whileWritingATapIsAStrokeBackspaceTakesOneBackAndSpaceCommits 0.0 s |
| HW-36 | 通过 | KeyHandwritingUatTest.theOtherKeyboardsAreWrittenOnToo 0.4 s |
| HW-37 | 通过 | KeyHandwritingUatTest.englishKeysGoStraightOnTheRecognizerNotMade 0.1 s；KeyHandwritingUatTest.urlAndEmailFieldsAreWrittenOn 0.1 s；KeyHandwritingUatTest.notInAPasswordFieldNorEnglishNorQuickInputNorWhileTalkBackExplores 0.2 s |
| HW-40 | 通过 | HandwritingUatTest.aHeldCharactersCardThenItsButtonsAndTheMenu 0.1 s；CardNavTest.aCharacterLookedUpIsItsCardAtOnceAndNoCardItsTitle 0.0 s；EnginesHandwritingReadingsTest.theCardOfAWrittenCharacterOrOneLookedUp 0.0 s |
| HW-41 | 通过 | KeyHandwritingUatTest.aStrokeOnTheLettersIsReadAsTheInputMethodsHandwritingNoKeyPressed 0.1 s；KeyHandwritingUatTest.turnedOffTheLettersAreTyped 0.0 s；HandwritingUatTest.theToolbarsButtonTurnsHandwritingOffAndOn 0.0 s |
| HW-42 | 通过 | KeyHandwritingUatTest.whileWritingATapIsAStrokeBackspaceTakesOneBackAndSpaceCommits 0.0 s |
| HW-43 | 通过 | KeyHandwritingUatTest.shiftIsWrittenOn 0.0 s；KeyHandwritingUatTest.shiftIsWrittenOnWithACharacterHalfWritten 0.1 s；KeyHandwritingUatTest.theCommaIsAKeyAndAStrokeAcrossSpaceTypesNoSpace 0.1 s |
| HW-44 | 通过 | KeyHandwritingUatTest.theOtherKeyboardsAreWrittenOnToo 0.4 s；KeyHandwritingUatTest.anotherInputMethodAndBackTheToggleIsKept 0.1 s；HandwritingModeTest.offeredInEveryChineseInputMethodNotEnglishNorAPassword 0.0 s |
| HW-45 | 通过 | HandwritingUatTest.theCandidateBarsButtonIsLitWhileHandwritingIsOnAndTurnsItOff 0.2 s |
| HW-46 | 通过 | InkOverTest.aFirstStrokeWhilePinyinHasSomethingTypedPutsItsFirstCandidateInThenWrites 0.0 s；EnginesInkOverTest.aStrokeWhilePinyinIsTypedPutsItsFirstCandidateInThenIsWritten 0.0 s |
| HW-47 | 通过 | KeyHandwritingUatTest.anotherInputMethodAndBackTheToggleIsKept 0.1 s |
| HW-48 | 通过 | KeyHandwritingUatTest.theKeyboardHiddenAndShownAgainStillWrites 0.1 s |
| HW-49 | 通过 | KeyHandwritingUatTest.notInAPasswordFieldNorEnglishNorQuickInputNorWhileTalkBackExplores 0.2 s；KeyHandwritingUatTest.outOfQuickInputTheLettersAreWrittenOnAgain 0.0 s |
| HW-50 | 通过 | KeyHandwritingUatTest.aShortSwipeIsAStrokeNotTheKeysCorner 0.1 s；KeyHandwritingUatTest.glideTypingWaitsWhileHandwritingIsOn 0.1 s；KeyHandwritingUatTest.strokeFilteringWaitsWhileHandwritingIsOn 0.0 s |
| HW-51 | 通过 | EnginesHandwritingReadingsTest.aWrittenCharacterShowsItsReadingsTheWordsFirst 0.0 s；EnginesHandwritingReadingsTest.aCharacterPinyinLooksUpAfterWritingShowsOneReading 0.0 s；EnginesInkOverTest.pinyinsOwnCandidatesOfferPinningAfterWritingHandwritingsDoNot 0.0 s |
| HW-52 | 通过 | KeyHandwritingUatTest.aStrokeStartsInTheSplitGap 0.0 s |
| HW-53 | 通过 | KeyHandwritingUatTest.aFingerRestingThroughSeveralStrokesIsNoInk 0.0 s；KeyHandwritingUatTest.aThumbHoldingSpaceLetsTheLettersBeWrittenOn 0.1 s；KeyHandwritingUatTest.theThumbLiftedMidStrokeLeavesTheStrokeAlone 0.0 s；KeyHandwritingUatTest.aFingerDownAndUpWhileWritingIsNotHeard 0.1 s；GlideTouchTest.handwritingWithAThumbRestingEachDownOnTheLettersWritesAgain 0.0 s |
| KB-01 | 通过 | BarUatTest.lettersTypedPutTheCandidatesOnTheBar 0.1 s |
| KB-02 | 通过 | KeysUatTest.englishLettersTypeThemselvesASpaceAfter 0.2 s |
| KB-03 | 通过 | KeyboardUatTest.swipingALetterUpTypesItsCorner 0.0 s |
| KB-04 | 通过 | KeyboardUatTest.aLongPressLetGoTypesTheCorner 0.0 s |
| KB-05 | 通过 | KeyboardUatTest.aLongPressesChoicesTypeWhereTheFingerIs 0.0 s |
| KB-06 | 通过 | KeyboardUatTest.cornersShowChinesePunctuationWhileChinese 0.0 s |
| KB-07 | 通过 | KeysUatTest.shiftCapitalisesTheNextLetter 0.2 s |
| KB-08 | 通过 | KeyboardUatTest.shiftTwiceLocksCaps 0.0 s |
| KB-09 | 通过 | KeyboardUatTest.backspaceOnce 0.0 s |
| KB-10 | 通过 | KeyboardFieldsUatTest.backspaceTakesAnEmojiWithItsSkinToneWhole 0.0 s |
| KB-100 | 通过 | AsIsPunctuationTypedTest.notMarkedItIsChinesePunctuationAsEver 0.3 s；AsIsPunctuationTypedTest.englishTypesTheSameMarkedOrNot 1.0 s |
| KB-101 | 通过 | StrokeUatTest.aFingerThatSlidesShortOfTheLiftDistanceIsTheKeysTap 0.1 s；StrokeUatTest.aShortStrokeAsAnotherFingerLandsIsItsTapAndTheOtherKeyTypedToo 0.1 s |
| KB-102 | 通过 | StrokeUatTest.aTapNearTheEdgeSlidingOffTheKeyIsStillItsTap 0.0 s |
| KB-103 | 通过 | StrokeUatTest.aSlowStrokeIsReadBeforeAnyLongPress 0.1 s |
| KB-105 | 通过 | SwipePopupScreenshotTest.uprightOnTheCanvas 0.2 s；SwipePopupScreenshotTest.compactOnTheCanvas 0.2 s；SwipePopupScreenshotTest.floatingOnTheCanvas 0.2 s；SwipePopupScreenshotTest.turnedOnTheCanvas 0.2 s；KeyShortcutsScreenshotTest.theEditMenuOverTheSpace 0.1 s；PopupsTest.aMenusCellInFocusIsLargerAndReturnsColourOneDisabledFaded 0.0 s；PopupsTest.aMenusCellInFocusThatIsDisabledKeepsReturnsColourFaded 0.0 s；BuiltinThemeEquivalenceTest.theMenusCellInFocusStandsOutInEveryBuiltInTheme 0.0 s |
| KB-106 | 通过 | ShiftSeparatorCanvasTest.pinyinTypedSwapsShiftKeepingTheScenes 0.1 s；ShiftSeparatorCanvasTest.aFieldsActionAndTheSeparatorReuseTheKeptScenes 0.1 s |
| KB-107 | 通过 | ShiftSeparatorCanvasTest.theSeparatorKeepsShiftAsItWas 0.1 s；ShiftSeparatorCanvasTest.aThemesOwnShiftStaysShiftWhilePinyinIsTyped 0.1 s；ShiftSeparatorCanvasTest.aShiftKeptBesideTheSeparatorStaysShift 0.1 s；ShiftSeparatorCanvasTest.aThemesPlainApostropheKeyUsesUpShiftOnce 0.1 s；ShiftSeparatorCanvasTest.shiftDownAsTypingBeginsUpIsTheSeparator 0.1 s；ShiftSeparatorCanvasTest.theSeparatorLiftedAfterTypingEndedKeepsShiftOnce 0.1 s |
| KB-11 | 通过 | KeyboardUatTest.holdingBackspaceRepeatsFasterTillLetGo 0.0 s |
| KB-110 | 通过 | AsIsPunctuationTypedTest.aMarkedBracketGoesInPairedAfterTheCandidate 0.3 s |
| KB-111 | 通过 | AsIsPunctuationTypedTest.englishPairsTheBracketMarkedOrNot 0.4 s |
| KB-112 | 通过 | BackspaceHoldHostTest.aHoldBegunTypingPinyinStopsOnceThePinyinIsGone 0.4 s；BackspaceHoldHostTest.aHoldBegunWithNothingTypedDeletesTheFieldsText 0.3 s；BackspaceHoldHostTest.tapsStillDeleteTheFieldsTextOneByOneAfterThePinyin 0.2 s；BackspaceHoldHostTest.pinyinCommittedByAnotherFingerBeforeTheFirstRepeatLeavesTheFieldAlone 0.2 s；BackspaceHoldHostTest.aHoldBegunOnEnglishsWordInTheFieldStopsOnceTheWordIsGone 0.4 s；BackspaceHoldHostTest.aHardwareBackspaceHeldWhileTypingStopsOnceThePinyinIsGone 0.3 s |
| KB-113 | 通过 | InputMethodCommandsHostTest.aSwipeOfSwitchInputMethodIsTheGlobesTap 0.3 s；InputMethodCommandsHostTest.aSwipeOfSwitchInputMethodWhilePinyinIsTypedIsTheGlobesTapToo 0.5 s |
| KB-114 | 通过 | InputMethodCommandsHostTest.aSwipeOfChooseInputMethodPicksFromItsMenu 0.2 s；InputMethodCommandsHostTest.aPickWhilePinyinIsTypedIsTheGlobesTapToo 0.3 s；InputMethodCommandsHostTest.aMenuThatCannotOpenIsTheGlobesLongPress 0.2 s；InputMethodCommandsHostTest.aPickBecomesTheDefault 0.2 s；InputMethodCommandsHostTest.withOneInputMethodItsMenuIsItAndMore 0.2 s；InputMethodCommandsHostTest.theFingerStartsWhereTheGlobeWouldGo 0.2 s |
| KB-115 | 通过 | InputMethodCommandsHostTest.aMenuOpenedByASwipeDownCancelsBackUpOnTheKeyNotGoingOnDown 0.2 s；PopupMenuUiTest.aFixedMenuOpenedDownCancelsBackUpOnTheKeyNotGoingOnDown 0.0 s；PopupFocusTest.aMenuOpenedDownCancelsBackUpOnTheKeyAndNeverGoingOnDown 0.0 s |
| KB-116 | 通过 | KeyShortcutsHostTest.selectToStartAndToEndFromTheMiddleOfTheWholeField 0.3 s；KeyShortcutsHostTest.selectToAnEdgeKeepsTheSelectionsFarEnd 0.5 s；KeyShortcutsHostTest.selectToAnEdgeCommitsWhatIsTypedFirst 0.1 s；KeyShortcutsHostTest.aRawKeyFieldIsSentNothingAndToldSo 0.3 s；SelectToEdgeTest.theCursorIsPutOnTheFarEndOnlyForASelection 0.0 s |
| KB-117 | 通过 | ScrollColumnMenuTest.aHeldItemsMenuStaysAfterTheLiftAndMovesToTheFrontUndone 0.1 s；ScrollColumnMenuTest.aFingerDriftingAfterTheMenuOpensPicksNothing 0.1 s；ScrollColumnMenuTest.removingSaysWhatAndIsUndoneWhereItWas 0.1 s；ScrollColumnMenuTest.anUndoAfterTheListChangedElsewhereLeavesIt 0.1 s；ScrollColumnMenuTest.aListChangedUnderAnOpenMenuClosesItAndItsPickDoesNothing 0.1 s；ScrollColumnMenuTest.theMenuClosesWhen 0.4 s；ScrollColumnMenuTest.theOnlyItemHasNoRemove 0.1 s；ScrollColumnMenuTest.anAddressFieldsListIsTheOneChanged 0.1 s；ScrollColumnMenuTest.editOpensTheListsCard 0.1 s；ScrollColumnMenuTest.aDragHeldStillShowsNoMenu 0.1 s；ScrollColumnMenuTest.syllablesAreNotHeld 0.0 s；ScrollColumnMenuTest.aNewerVersionsListsAreNotChanged 0.1 s；ScrollColumnMenuTest.beforeTheFirstUnlockTheListsAreNotChanged 0.1 s；ScrollColumnMenuTest.aListChangedUnderAHeldItemShowsNoMenu 0.1 s |
| KB-118 | 通过 | NumberColumnTest.aCommandInTheColumnRunsOnATap 0.1 s；ScrollColumnMenuTest.aCommandInTheNineKeysColumnRunsOnATap 0.1 s |
| KB-119 | 通过 | CommandTextMarksUatTest.aCommandSetAsTextDrawsItsNameTheOthersTheirIcons 0.1 s；CommandTextMarksTest.aCommandsNameIsDrawnWhereItsIconWas 0.0 s |
| KB-12 | 通过 | KeyboardUatTest.swipingBackspaceLeftSelectsAndDeletes 0.0 s |
| KB-120 | 通过 | CommandTextMarksUatTest.aNameSqueezedPastReadingIsTheCommandsIcon 0.1 s；CommandTextMarksUatTest.aChineseNameSqueezedPastReadingIsTheIconToo 0.1 s；CommandTextMarksTest.aNameWithNoRoomIsTheCommandsIcon 0.0 s；CommandTextMarksTest.aNameSqueezedPastReadingIsTheCommandsIcon 0.0 s |
| KB-121 | 通过 | KeyMarksEverywhereUatTest.commandsDrawnAsTextOverNothingUpright 48.5 s；KeyMarksEverywhereUatTest.commandsDrawnAsTextOverNothingTurned 14.1 s |
| KB-122 | 通过 | CommandTextMarksUatTest.aFunctionKeysCommandAsTextToo 0.1 s |
| KB-123 | 通过 | CommandTextMarksUatTest.theNineKeysDrawTheNameToo 0.1 s |
| KB-127 | 通过 | BarThemeTest.aThemeOfNoneOfItIsTheBarOfBefore 0.0 s；BarThemeTest.theFirstCandidateHasTheBlock 0.3 s；BarThemeTest.aTranslucentBarIsTakenOverTheKeyboard 0.0 s；BarThemeTest.theBuiltInPacksBlocksAreSeenAndTheirWordsRead 0.0 s；BarLookTest.theFirstHasABlockWhereTheThemeSetsItNone 0.0 s；BarLookTest.theBlockIsTheTextsTintWhereTheAccentIsNotSeen 0.0 s；BarLookTest.theFirstsWordsReadOnTheBlock 0.0 s；BarLookTest.theBuiltInThemesBlocksAreSeen 0.0 s |
| KB-128 | 通过 | BarThemeTest.theBarDrawsAsFirstTheOneItIsToldLeads 1.2 s；QuickPhraseTest.theBarLeadsWithTheLitOneElseNone 0.0 s；DropPredictionsTest.theBarLeadsWithWhatSpaceTakes 0.0 s；TableWordLearningTest.aSpaceTakesThePredictionShownOnlyWithTheSwitchOn 0.0 s；PinyinSpacePicksTest.aSpaceTakesTheFirstPredictionShownOnlyWithTheSwitchOn 0.0 s |
| KB-129 | 通过 | BarThemeTest.theSwitchIsOffTillTurnedOn 0.1 s；BarLookTest.aThemesOwnFirstFillIsKeptAndTransparentIsNone 0.0 s |
| KB-13 | 通过 | KeyboardUatTest.swipingBackspaceWhileTypingClearsThePinyin 0.0 s |
| KB-130 | 通过 | BarLookTest.theBlockTakesTheCandidatesOwnShape 0.0 s；BarLookTest.theSampleBarDrawsTheBlock 0.0 s |
| KB-131 | 通过 | PagedCandidatesUiTest.theWindowsFirstIsItsCursors 0.0 s |
| KB-132 | 通过 | ExpandedBackspaceUatTest.overTheNineKeysTheColumnHasBackspaceOnTopAndItDeletes 0.2 s；BackspaceTopTest.theBoardsOfBackspaceOnTopAreTheNineKeysTheStrokesAndTheNumbersInEveryForm 0.0 s；BackspaceTopTest.theColumnHasBackspaceFirstOverSuchABoardTheOthersInTheirOrderBelow 0.0 s |
| KB-133 | 通过 | ExpandedBackspaceUatTest.overTheOtherKeyboardsTheColumnIsAsBefore 0.2 s；ExpandedBackspaceUatTest.eachOpeningFollowsTheKeyboardShownThen 0.1 s |
| KB-134 | 通过 | ExpandedBackspaceUatTest.floatingAndOneHandedAlike 0.2 s；ExpandedBackspaceUatTest.splitAlike 0.1 s；ExpandedBackspaceUatTest.turnedAlike 0.1 s |
| KB-135 | 通过 | ExpandedBackspaceUatTest.anOwnLayoutIsFollowedWhereItsBackspaceIs 0.1 s；ExpandedBackspaceUatTest.anOwnTwentySixKeysWithBackspaceOnTopHasTheColumnsOnTop 0.1 s |
| KB-137 | 通过 | BackspaceTopTest.theBoardsOfBackspaceOnTopAreTheNineKeysTheStrokesAndTheNumbersInEveryForm 0.0 s |
| KB-14 | 通过 | HostCasesUatTest.commaAndFullStopAfterChineseAreChinese 0.2 s |
| KB-140 | 通过 | BaseKeyboardTest.aLetterRolledOffItsKeyTypesItTillAKeyAway 0.1 s；NeighbourTouchTest.aTapRolledOffItsKeyGoesWithWhereItCameDown 0.2 s |
| KB-141 | 通过 | CommandTextMarksUatTest.aUsersOwnLabelIsDrawnOnEveryBoard 0.1 s；KeyResolverTest.aUsersAliasIsDrawnAsAName 0.0 s；CommandTextMarksTest.aUsersAliasIsDrawnAsANameThenCutThenItsSign 0.0 s |
| KB-142 | 通过 | KeyResolverTest.luan17sKeysAreItsOwnTheFullKeyboardsAsBuiltIn 0.0 s |
| KB-143 | 通过 | RenamedKeysTest.luan17sKeysTakeTheFullKeyboardsSettingsOnceAsTheyAre 0.0 s |
| KB-144 | 通过 | SwipeSlotsUatTest.underStrokeFilterAKeysOwnWayWinsItsOtherWaysAndOtherKeysStillDraw 0.0 s；KeySwipeTest.theWaysAKeysOwnSwipeWinsAreTheOnesTheUserSetToATextOrACommand 0.0 s；GlideTouchTest.aStrokeAlongAWayTheKeySetIsTheKeysOtherWaysStillDrawn 0.0 s |
| KB-145 | 通过 | InputMethodCommandsHostTest.theGlobesPickerOpensTheSystemsKeyboardSettings 0.2 s |
| KB-15 | 通过 | HostCasesUatTest.aCommaAfterADigitIsChinese 0.1 s |
| KB-16 | 通过 | KeyboardUatTest.holdingTheCommaOffersTwoRows 0.0 s |
| KB-17 | 通过 | KeyboardUatTest.spaceSlidesMoveTheCursor 0.0 s |
| KB-18 | 通过 | KeysUatTest.spaceCommitsTheFirstCandidate 0.3 s |
| KB-19 | 通过 | KeysUatTest.returnCommitsTheLettersAsTyped 0.3 s |
| KB-20 | 通过 | KeyboardUatTest.searchFieldsReturnSearches 0.0 s |
| KB-21 | 通过 | KeyboardUatTest.nextFieldsReturnGoesOn 0.0 s |
| KB-22 | 通过 | KeyboardUatTest.addressFieldHasSlashDotAndDotCom 0.0 s |
| KB-23 | 通过 | KeyboardUatTest.holdingDotComOffersMore 0.0 s |
| KB-24 | 通过 | KeysUatTest.anEmailFieldsLettersBeforeAtAreCommittedAsTyped 0.5 s |
| KB-25 | 通过 | HostCasesUatTest.anAddressFieldTypesDigitsAndMarksAsTheyAre 0.1 s |
| KB-26 | 通过 | PairsUatTest.aBracketComesInPairsTheCursorBetween 0.0 s |
| KB-27 | 通过 | PairsUatTest.theClosingBracketStepsOverTheOneThere 0.0 s |
| KB-28 | 通过 | PairsUatTest.backspaceRightAfterDeletesThePair 0.0 s |
| KB-30 | 通过 | KeyboardUatTest.aKeyHeldShowsItLarger 0.0 s |
| KB-32 | 通过 | KeyboardUatTest.glideIsOffByDefault 0.1 s |
| KB-33 | 通过 | KeyboardFieldsUatTest.aGlideDrawsTheFingersTrail 0.1 s；TextSceneWiringTest.aGlideReadsEachLetterWhereTheKeySendingItIsWhateverItsId 0.0 s；HostCasesUatTest.aGlideGoesInWithItsSpaceItsWordChangedOrErasedWholeAMarkTakesTheSpace 0.2 s |
| KB-348 | 通过 | TypedPairsUatTest.aSwipesPairLeavesTheCursorBetween 0.1 s；AutoPairsTest.aWholePairTypedGoesInWithTheCursorBetween 0.0 s |
| KB-349 | 通过 | TypedPairsUatTest.aLongPressListsPairLeavesTheCursorBetween 0.1 s |
| KB-35 | 通过 | KeyboardUatTest.tapsShortSwipesAndHoldsAreNoGlide 0.0 s |
| KB-350 | 通过 | SwipeSlotsUatTest.aSwipeThatEditsRightAfterAPickRunsAtOnce 0.0 s |
| KB-351 | 通过 | SwipeSlotsUatTest.withoutTheStrokeFilterAnEditingSwipeWhileTypingDoesNothingTheSwitchOffRunsIt 0.0 s |
| KB-352 | 通过 | SwipeSlotsUatTest.whileTypingTheFirstsSwitchesAndTheSpacesSwipesStillRun 0.0 s；SwipeSlotsUatTest.inEnglishATappedLetterLeavesTheEditingSwipesBe 0.0 s；SwipeSlotsUatTest.aLetterWhoseReportNeverComesGuardsOnlyAWhile 0.0 s；SwipeSlotsUatTest.aSwipeDownInALettersWaitIsGuardedToItsLiftThoughTheWaitEnds 0.0 s |
| KB-353 | 通过 | StrokeUatTest.withPlainKeysAKeyWithASwipeDownCommandStartsNoStroke 0.0 s |
| KB-36 | 通过 | KeyboardFieldsUatTest.noGlideInAPasswordAnAddressOrAnEmail 0.1 s |
| KB-370 | 通过 | KeyboardUatTest.holdingReturnBreaksTheLineWithoutSending 0.0 s；KeyboardUatTest.holdingReturnInAFieldOfOneLine 0.1 s |
| KB-371 | 通过 | DoubleSpaceUatTest.aQuickSecondSpaceTypesTheChosenMarkInPlaceOfTheFirst 0.2 s；DoubleSpaceUatTest.stillTypingAfterTheFirstTheSecondIsASpace 0.1 s；DoubleSpaceUatTest.offOrSlowTwoSpacesStayTwoSpaces 0.3 s；DoubleSpaceUatTest.inAPasswordOrPhoneFieldTwoQuickSpacesStayTwo 0.3 s；DoubleSpacePinyinUatTest.afterACandidateTheMarkFollowsIt 0.1 s；DoubleSpacePinyinUatTest.aKeyStraightAfterTheSecondComesAfterTheMark 0.3 s；DoubleSpacePinyinUatTest.underEnglishPunctuationTheMarkIsHalfWidth 0.2 s；EditorTraitsTest.aTerminalAPasswordANumberAPhoneOrADateIsTypedAsIs 0.0 s |
| KB-372 | 通过 | SwipeSlotVariablesTest.typedAndDrawnFilledIn 0.0 s；SwipeSlotVariablesTest.aLabelOfVariablesIsDrawnFilledIn 0.0 s |
| KB-373 | 通过 | SwipeSlotsUatTest.aRightSwipeOnTypesItsTextItsMarkAtTheRightSide 0.0 s；SwipeSlotsUatTest.sidesOffNoMarkAndTheMoveAsBefore 0.0 s |
| KB-374 | 通过 | SwipeSlotsUatTest.withGlideTypingPickedNoRightSwipeNorMarkTillItIsOff 0.0 s |
| KB-375 | 通过 | SwipeSlotsUatTest.rightAloneOnASwipeRightPastAKeysWidthStaysAndTypes 0.0 s；SceneTouchTest.onlyRightOnTheSpaceAndBackspaceSwipesAndTapsAsEver 0.1 s |
| KB-376 | 通过 | PopupOverridesFragmentTest$Sides.aRightCommandUnderPlainKeysSaysTheKeyStartsNoStroke 2.6 s；SwipeSlotsUatTest.underStrokeFilterAKeysOwnRightSwipeWinsAndOtherKeysStillDrawAcross 0.0 s |
| KB-378 | 通过 | SwipesAfterTypingUatTest.everySwipeRunsOnKeysFirstAskedForWhileTyping 1.0 s |
| KB-38 | 通过 | KeyboardUatTest.holdingTheSpaceSetToNothingIsOneSpace 0.0 s |
| KB-39 | 通过 | KeyboardUatTest.shiftChangesAllThreeRows 0.1 s |
| KB-41 | 通过 | KeyboardUatTest.aFirstMoveSidewaysAfterSlippingOffKeepsThePopup 0.0 s |
| KB-42 | 通过 | StrokeUatTest.aStrokeDrawnWhilePinyinIsTypedIsSentAsOneTheKeysNone 0.0 s；StrokeUatTest.theNineAndFourteenKeysSendAStrokeToo 0.1 s；StrokeUatTest.aStrokeStartsInTheSplitGapTooATapOrAGlideThereDoNothing 0.1 s；StrokeUatTest.aSecondFingerOnALetterWhileOneRestsInTheGapTypesIt 0.0 s；StrokeUatTest.aStrokeFromTheGapCancelledSendsNothingAndLeavesNoTrail 0.0 s；StrokeUatTest.noOtherLayoutHasAGap 0.2 s；StrokeUatTest.theSweepFindsTheSplitGap 0.1 s；StrokeUatTest.anAddresssFieldDrawsStrokesAPasswordsNone 0.1 s |
| KB-43 | 通过 | StrokeUatTest.withNothingTypedGlideChosenOrEnglishNoStrokeIsSent 0.1 s；StrokeUatTest.anAddresssFieldDrawsStrokesAPasswordsNone 0.1 s |
| KB-44 | 通过 | AddressUatTest.anEmptyEmailFieldOffersTheSuffixesTheCursorStaysBeforeTheAt 0.1 s |
| KB-45 | 通过 | AddressUatTest.aNameTypedGetsTheSuffixTheCursorAtTheEnd 0.1 s |
| KB-46 | 通过 | AddressUatTest.afterTheAtTheLettersTypedFilter 0.1 s |
| KB-47 | 通过 | AddressUatTest.aUrlFieldGetsItsStartsThenTheSuffixes 0.1 s |
| KB-48 | 通过 | AddressUatTest.theUsersOwnListsAreOffered 0.2 s |
| KB-49 | 通过 | AddressUatTest.addressesTypedAreRememberedAndTheirSuffixesComeFirst 0.2 s |
| KB-50 | 通过 | AddressUatTest.incognitoFieldsAndNoHabitsLearnNothing 0.2 s |
| KB-51 | 通过 | AddressUatTest.aRestartedFieldOffersNothingOfTheOneBefore 0.1 s |
| KB-52 | 通过 | AddressUatTest.halfAnAddressIsNotLearnedTillTheFieldIsLeft 0.6 s |
| KB-53 | 通过 | AddressUatTest.anAddressTheAppFilledInIsNotLearnedWhateverIsSelected 0.1 s |
| KB-54 | 通过 | AddressUatTest.aSuffixHalfTypedIsFinished 0.1 s |
| KB-55 | 通过 | AddressUatTest.beforeTheFirstUnlockOrInALongTextNothingIsLearned 0.1 s |
| KB-56 | 通过 | AddressUatTest.fieldsThatShareANameAreToldApartByTheirText 0.2 s |
| KB-57 | 通过 | AddressUatTest.theLastFieldIsLearnedAsTheKeyboardGoesNotWhatTheSettingsForgot 0.1 s |
| KB-58 | 通过 | AddressUatTest.onlyTheAddressAddedToWhatTheFieldStartedWithIsLearned 0.1 s |
| KB-59 | 通过 | AddressUatTest.aUrlFieldsStartingHostIsNotCountedAddedOnesAre 0.1 s |
| KB-60 | 通过 | HostCoreContractTest.an app unbound clears the panel its focus out dropped before no context is active 0.0 s |
| KB-61 | 通过 | BaseKeyboardTest.aLettersSwipeDownIsItsShortcutAndUpItsFirst 0.2 s |
| KB-62 | 通过 | KeyShortcutsHostTest.aClearMadeBeforeTheCursorsReportIsInIsPutBackWithTheCursorWhereItIsReportedThen 0.1 s；UndoChipTest.theEditMenuPutsAwayWhatWasDoneAndHidesAFailureTillItGoes 0.0 s；BaseKeyboardTest.theSpaceUpIsTheEditMenuAndTheBackspaceUpAndDownClearAndRestore 0.2 s；SwipePopupScreenshotTest.theEditMenuIsAboveTheKeyboardAndPicksAsBefore 0.1 s；SwipePopupScreenshotTest.aFailureIsHiddenUnderTheEditMenuAndBackAsItGoes 0.1 s；SwipePopupScreenshotTest.theEditMenusCellsAreReadByTheirLabels 0.1 s；HostCoreEnginesTest.what is typed is cleared without a commit and typed again 0.0 s；HostCoreEnginesTest.what is typed after a syllable taken off the nine keys' bar is never typed again 0.0 s；EditPlanTest.nothingReadBeforeAReportedCursorPutsWhatIsAfterBackAtThatCursor 0.0 s；EditPlanTest.aShortReadClearsWhatWasGivenAndPutsBackJustThatAtTheCursor 0.0 s；EditPlanTest.aShortReadClearIsNotPutBackOnceSomethingWasTypedBeforeTheCursor 0.0 s；EditPlanTest.aClearAtTheLimitWithTheCursorReportedAheadKeepsWhatIsAfterTheCursor 0.0 s；EnginesTest.aSyllableTakenOffTheBarIsAPick 0.0 s |
| KB-63 | 通过 | BaseKeyboardTest.aKeysOwnTextShortcutIsWhatItsSwipeRuns 0.1 s |
| KB-64 | 通过 | DeletionRunTest.backspacesOneAfterAnotherArePutBackTogetherTheCursorWhereItWas 0.0 s；DeletionRunTest.somethingTypedBetweenStartsAnotherRunAndNoneIsPutBackOnceTyped 0.0 s |
| KB-65 | 通过 | SwipePopupScreenshotTest.theBubbleSaysTheShortcutFitted 0.1 s；GroupedKeyboardTest.aSwipesShortcutShowsAsItIsNamedNotInTheLettersCase 0.0 s |
| KB-66 | 通过 | KeyMarkPositionSettingsTest.theWaysInOneDialogStoredAtOk 0.2 s；KeyMarkPositionSettingsTest.withGlideLeftAndRightGreyedAndKept 0.3 s；KeyMarkPositionSettingsTest.aPlaceAnotherWayOnHasIsGreyedAndSaysWhich 4.1 s；KeyMarkPositionSettingsTest.placedFloating 1.0 s；KeyMarkPositionSettingsTest.placedSplit 0.1 s；KeyMarkPositionSettingsTest.placedOneHanded 0.1 s；KeyMarksUatTest.eachWhereItsSettingSays 0.1 s；KeyMarksUatTest.theSwipesTurnedTheMarksStay 0.0 s；KeyMarksUatTest.onePlaceStoredInBothTheSymbolYields 0.1 s；KeyMarksUatTest.theFirstOpenIsAsAfterAnySettingChanges 0.6 s；KeyMarksUatTest.aLongPressTurnedOffPlacesTheMarksAsAKeyboardMadeWithIt 0.1 s；KeyMarksUatTest.eitherChangedTheKeyboardIsMadeAnew 0.1 s；KeyMarksUatTest.turnedTheSymbolWhereTheNewOrientationPutsIt 0.1 s；KeyMarksScreenshotTest.everyPlaceOnTheKeyboards 2.1 s；KeyMarksScreenshotTest.everyPlaceCompact 0.9 s；AppPrefsTest.theSymbolStoredInTheShortcutsPlaceStoredWhereItReads 0.0 s |
| KB-67 | 通过 | KeyMarksEverywhereUatTest.noKeyDrawsTwoThingsOverEachOtherUpright 58.7 s；KeyMarksEverywhereUatTest.noKeyDrawsTwoThingsOverEachOtherTurned 14.6 s；KeyMarksScreenshotTest.noRoomAnotherCornerOfTheKey 0.2 s |
| KB-68 | 通过 | LetterCaseScreenshotTest.pinyinAlwaysUpper 0.1 s；LetterCaseScreenshotTest.pinyinAlwaysLowerWithShiftOn 0.1 s；LetterCaseScreenshotTest.pinyinFollowingShift 0.1 s；LetterCaseScreenshotTest.englishIgnoresIt 0.1 s；LetterCaseScreenshotTest.fourteenAndNineKeysAlwaysLower 0.2 s；LetterCaseScreenshotTest.englishNineKeysIgnoreIt 0.1 s；LetterCaseScreenshotTest.switchingInputMethodsInOneKeyboard 0.0 s；LetterCaseScreenshotTest.whatIsTypedIsUnchanged 0.3 s；LetterCaseScreenshotTest.aTableLetterWithNoRootIsReadAsEver 0.1 s |
| KB-69 | 通过 | KeyShortcutsHostTest.swipeSelectSelectsFromTheCursorAsTheFingerMovesSideways 0.2 s；KeyShortcutsHostTest.swipeSelectCommitsWhatIsTypedFirst 0.1 s；KeyShortcutsHostTest.swipeSelectStepsOverAnEmojiWhole 0.2 s |
| KB-70 | 通过 | KeyboardUatTest.spaceSlidesUpAndDownAfterSideways 0.0 s；KeyboardUatTest.spaceSlidesDiagonallyMovesBothWaysInOneSample 0.0 s；KeyboardUatTest.spaceSlidesNoLine 0.1 s |
| KB-71 | 通过 | SpaceCursorTest.whetherALineKeyIsSent 0.0 s；SpaceCursorTest.aHeldLineGoesToTheFieldsEdge 0.0 s |
| KB-73 | 通过 | KeysEverywhereUatTest.commaIsOneKey 0.2 s |
| KB-74 | 通过 | KeysEverywhereUatTest.commaEditedOnceEverywhere 0.2 s |
| KB-75 | 通过 | KeysEverywhereUatTest.commaFirstDrawnAndTyped 0.2 s；KeysEverywhereUatTest.heldAndLetGoTypesTheFirst 0.1 s；KeysEverywhereUatTest.heldAndLetGoTypesTheFirstOnANarrowKeyboard 0.1 s |
| KB-76 | 通过 | KeysEverywhereUatTest.nineKeysOneThroughThePunctuationEverywhereAndSharedOnceEdited 0.1 s；KeysEverywhereUatTest.nineKeysOnesTapCyclesThePunctuationAsItMapsInBothLanguages 0.1 s |
| KB-77 | 通过 | KeysEverywhereUatTest.nineKeysFiveSymbolsSharedLettersByInputMethod 0.1 s |
| KB-78 | 通过 | KeysEverywhereUatTest.zhuyinNinesToneAndSlot 0.1 s；KeysEverywhereUatTest.zhuyinNinesToneOff 0.1 s |
| KB-79 | 通过 | KeysEverywhereUatTest.fourteenKeysQwFirstDrawnAndTyped 0.1 s |
| KB-82 | 通过 | PanelKeysUatTest.aLayerOf16OnTheNarrowestOneHanded 0.1 s；PanelKeysUatTest.aLayerOf16Landscape 0.1 s；PopupEditorTest.addStopsAtSixteen 0.0 s |
| KB-83 | 通过 | DisplayIsTypedUatTest.everyKeyShowsWhatItTypes 1.2 s；DisplayIsTypedUatTest.aHeldKeysPopupIsTheResolvers 0.5 s；DisplayIsTypedUatTest.toggledWithTheKeyboardUp 0.2 s；DisplayIsTypedUatTest.ninesOneAndColumnAreHeldBackTillTheMarksAreKnown 0.1 s；KeysEverywhereUatTest.aLetterFirstSwipedShowsAsItTypes 0.1 s |
| KB-85 | 通过 | SwipeSelectLinesHostTest.swipeSelectMovesItsFreeEndALineUpAndDown 0.3 s |
| KB-88 | 通过 | KeyShortcutsHostTest.whereOneSideOfTheCursorIsNotGivenTheOtherIsClearedAndPutBackAtTheCursor 0.2 s；KeyShortcutsHostTest.whereNothingBeforeTheCursorIsGivenWhatIsTypedIsPutBackUnlessSomethingWasCommittedSince 0.4 s；KeyShortcutsHostTest.whereNothingBeforeTheCursorIsGivenAFieldWithNothingAfterItIsNotTakenForAnEmptyOne 0.1 s；EditPlanTest.aLongFieldAfterACursorWithTextBeforeItNotReadKeepsThatText 0.0 s；EditPlanTest.aClearWithASideNotGivenIsNotPutBackOnceSomethingIsTyped 0.0 s |
| KB-89 | 通过 | KeyMarksUatTest.theTopIsTheTopEdgesMiddle 0.1 s；BackspaceMarksTest.backspacesIconStaysWhereItIsBetweenMarksOnOppositeSides 0.2 s |
| KB-90 | 通过 | T9UatTest.going123FromTheNineKeysMovesNoKey 0.0 s |
| KB-91 | 通过 | KeyboardUatTest.theSymbolPanelsRowIsBackThen123ThenTheLock 0.1 s |
| KB-92 | 通过 | PanelUatTest.everyWayBackSaysBack 0.2 s |
| KB-93 | 通过 | TextVariablesUatTest.anItemOfVariablesShowsAndTypesToday 0.0 s；TextVariablesUatTest.aLongValueIsCutInItsCellAndSaidWhole 0.0 s；TextVariablesUatTest.anItemPickedAfterMidnightTypesTheNewDay 0.0 s；TextVariablesUatTest.shownAgainTheCornerIsOfTheMinuteNow 0.0 s；TextVariablesUatTest.theCatchUpRedrawsOnlyForANewMinute 0.0 s |
| KB-94 | 通过 | TextVariablesUatTest.aSwipesTextOfVariablesTypesTheTimeItIsSwiped 0.0 s |
| KB-95 | 通过 | TextVariablesUatTest.withoutTheMarkAsWrittenWithItAsFilledIn 0.0 s |
| KB-97 | 通过 | TextVariablesUatTest.anItemOfVariablesFirstIsTypedBySwipingUp 0.0 s |
| KB-98 | 通过 | AsIsPunctuationTypedTest.aMarkedDotIsTypedAsItIsUnderChinesePunctuation 0.1 s |
| KB-99 | 通过 | AsIsPunctuationTypedTest.whilePinyinIsTypedTheCandidateGoesFirst 0.2 s；AsIsPunctuationTypedTest.aMarkedFirstIsTypedBySwipingUp 1.9 s |
| LC-01 | 通过 | StuckBarUatTest.theScreenTurnedMidPinyinKeepsIt 0.2 s |
| LC-03 | 通过 | StuckBarUatTest.pinyinLeftForAnotherAppAndBackLeavesNothing 0.2 s |
| LC-04 | 通过 | HostCasesUatTest.anotherFieldTappedWhilePinyinIsTypedLeavesNothing 0.2 s |
| LC-05 | 通过 | LifecycleUatTest.aNumberFieldThenTextIsLettersAgain 0.0 s |
| LC-06 | 通过 | LifecycleUatTest.anotherFieldFromTheSymbolsIsLetters 0.1 s |
| LC-07 | 通过 | LifecycleUatTest.hiddenAndShownAgainIsStillTheInputMethod 0.0 s |
| LC-09 | 通过 | LifecycleUatTest.systemDarkModeFlippedWhileShown 0.1 s |
| LC-14 | 通过 | StuckBarUatTest.aKeyboardSettingChangedMidPinyinDropsIt 0.1 s |
| LC-15 | 通过 | StuckBarUatTest.aThemeChangedMidPinyinDropsIt 0.1 s |
| LC-16 | 通过 | StuckBarUatTest.aViewMadeAnewMidPinyinShowsTheEnginesState 0.1 s |
| LC-17 | 通过 | StuckBarUatTest.aThemeChangedMidEnglishWordCommitsIt 0.2 s |
| LC-18 | 通过 | StuckBarUatTest.floatingAndDockedMidPinyinKeepIt 0.1 s |
| LC-20 | 通过 | AppLanguageUatTest.aLanguageChangedWhileTheHostStaysStartingSaysItMayNotHaveRestarted 0.1 s；DeveloperUatTest.restartedTheInstanceSaysDone 0.1 s；DeveloperUatTest.aRestartGivenUpOnAHostStillStartingSaysItMayNotHaveRestarted 0.1 s |
| LC-21 | 通过 | CodeInFieldUatTest.theCodeIsTheFieldsComposingTextTillAWordIsChosenAndGoesAsTheKeyboardDoes 0.1 s |
| LC-22 | 通过 | CodeInFieldUatTest.aSelectionAsTheCodeStartsKeepsTheCodeOnTheStripAndTheSelectionWhole 0.1 s |
| LC-23 | 通过 | CodeInFieldUatTest.aConnectionTheAppClosesFirstIsSentNothingAndTheNextFieldTakesItsOwnCode 0.1 s |
| LC-24 | 通过 | CommitKeptUatTest.theCodeInTheFieldWhenTheFieldDropsItsWritesAfterATurnIsKeptAndWrittenByATapOnItsLine 0.1 s；CodeInFieldUatTest.theScreenTurnedTakesTheCodeAwayProvenOurs 0.1 s；CodeInFieldUatTest.aScreenTheAppMakesAnewHasTheCodeLeftAsTextInTheNewField 0.2 s |
| LC-26 | 通过 | CodeInFieldUatTest.anAppsOwnRestartLeavesTheCodeAsTextAndFloatsItFromThen 0.1 s |
| LC-27 | 通过 | CodeInFieldUatTest.anAppThatRewritesTheCodeHasItLeftAndFloatsTheRest 0.1 s |
| LC-28 | 通过 | CodeInFieldUatTest.aFieldThatWillNotBeReadNeverHasTheCode 0.1 s |
| LC-29 | 通过 | CodeInFieldUatTest.aFieldThatCutsTheCodeShortKeepsWhatItTookAndFloatsTheRest 0.1 s |
| LC-30 | 通过 | CodeInFieldUatTest.aFieldThatClearsTheComposingTextHasTheCodeTakenAwayAndFloated 0.3 s |
| LC-31 | 通过 | CodeInFieldUatTest.aTerminalNeverHasTheCode 0.1 s |
| LC-32 | 通过 | CodeInFieldUatTest.anotherFieldTappedLeavesTheFirstWholeAndTheNextTakesItsOwnCode 0.2 s |
| LC-35 | 通过 | KeyHandwritingUatTest.theKeyboardHiddenAndShownAgainStillWrites 0.1 s；HostCasesUatTest.aCharacterNotCommittedIsPutInWhenTheKeyboardGoes 0.1 s |
| LC-36 | 通过 | CommitKeptUatTest.withTheCodeOnTheStripOrInTheBarWhatADeafFieldDroppedIsKeptTheSame 0.1 s；CommitKeptUatTest.aFieldThatTakesTheTextIsNeverSaidToHaveDroppedItHoweverLateItReports 0.1 s；CommitKeptUatTest.whatIsKeptGoesWithTheKeyboardAnotherFieldOrSomethingElseTypedAndStaysThroughATurnAndARestart 0.5 s；CommitKeptUatTest.aCommitMadeJustBeforeTheWaitForAnEarlierOneIsUpWaitsItsOwnTime 0.2 s；CommitKeptUatTest.aCommitFollowedByADeletionASendOrInputStartedAnewIsNotSaidToBeLostInAFieldThatReportsLate 0.2 s；CommitKeptUatTest.theKeptLineTappedWhileAnotherCommitWaitsWritesBothInTheOrderTyped 0.1 s；CommitKeptUatTest.theKeptLineTappedWhileACommitWaitsThatThenReportsIsStillWritten 0.1 s；CommitKeptUatTest.theKeptLineAskedForIsWrittenWhenTheWaitEndsHoweverItEnds 0.4 s；CommitKeptUatTest.theKeptLineGoesBeforeAuxBelowWhichKeepsItsFormatting 0.1 s；CommitCheckTest.a field that uses the text and puts its buffer back is not said to have dropped it 0.0 s |
| LC-37 | 通过 | CodeInFieldUatTest.theTouchKeyboardUpShowsNoFloatingWindowAsTheCodeMovesOrACommitIsKept 0.2 s |
| LC-41 | 通过 | EngineBridgeRemakeTest.aBrokenEngineIsRemadeByOneRestart 0.0 s；EngineBridgeRemakeTest.pastTwoRestartsThereIsNoEngineAndTheKeyboardSaysSo 0.0 s；EngineBridgeRemakeTest.anEngineFoundBrokenAtAPageDoorIsDownForThePages 0.1 s；EngineBridgeRemakeTest.anOldBridgesCloseLeavesTheNewEngine 0.0 s；EngineBridgeRemakeTest.anOldBridgesCloseLeavesTheNewEngineDown 0.0 s |
| LC-44 | 通过 | StartInputMethodUatTest.luan17IsDrawnFromTheFirstFrame 0.0 s |
| LC-45 | 通过 | StartInputMethodUatTest.theNineKeysAreDrawnFromTheFirstFrame 0.0 s |
| LC-46 | 通过 | StartInputMethodUatTest.aTablesKeysAreDrawnFromTheFirstFrame 0.0 s |
| LC-47 | 通过 | FoldableUatTest.turnedOverTheKeyboardAndTheCodeStay 0.0 s |
| LS-01 | 通过 | LandscapeUatTest.landscapeSplitsTheLetters 0.1 s |
| LS-03 | 通过 | LandscapeUatTest.bothHalvesType 0.0 s |
| LS-04 | 通过 | LandscapeUatTest.bothGsAndVsTypeTheSame 0.0 s |
| LS-05 | 通过 | LandscapeUatTest.swipeAndLongPressOnTheHalves 0.0 s |
| LS-09 | 通过 | LandscapeUatTest.splitOffTakesAtOnce 0.1 s |
| LS-10 | 通过 | LandscapeUatTest.thePreviewSplitsToo 0.2 s |
| LS-13 | 通过 | LandscapeUatTest.addressFieldSplitBottomRow 0.0 s |
| LS-14 | 通过 | LandscapeUatTest.numbersAtTheRightWithTheirBar 0.1 s |
| LS-15 | 通过 | LandscapeUatTest.theArrowMovesItAcrossAndItStays 0.1 s |
| LS-16 | 通过 | LandscapeUatTest.lettersAgainFullAndSplit 0.0 s |
| LS-17 | 通过 | LandscapeUatTest.symbolsAtTheSide 0.1 s |
| LS-18 | 通过 | LandscapeUatTest.emojiAtTheSide 0.0 s |
| LS-19 | 通过 | LandscapeUatTest.clipboardAtTheSide 0.1 s |
| LS-20 | 通过 | LandscapeUatTest.nineKeysAtTheSide 0.1 s |
| LS-22 | 通过 | LandscapeUatTest.fullWidthTakesTheWholeWidth 0.0 s |
| LS-23 | 通过 | LandscapeUatTest.dockGreyedWhenSplitIsOff 0.1 s |
| LS-24 | 通过 | LandscapeUatTest.portraitPanelsFull 0.1 s |
| LS-24a | 通过 | LandscapeUatTest.portraitAlwaysSplitPanelsFull 0.1 s |
| LS-25 | 通过 | LandscapeUatTest.numberFieldDocked 0.0 s |
| LS-27 | 通过 | LandscapeUatTest.tallestLeavesTheApp120dp 0.1 s |
| LS-28 | 通过 | LandscapeUatTest.candidatesAcrossTheWidth 0.0 s |
| LS-29 | 通过 | LandscapeUatTest.splitShuangpinHasNoSemicolonKey 0.1 s |
| LS-30 | 通过 | LandscapeUatTest.theFourteenKeysAtTheSideWithTheirCodeRow 0.1 s；LandscapeUatTest.theFourteenKeysOneHandedFloatingAndAsTheThemesPreviewHasThem 0.1 s |
| LS-31 | 通过 | LandscapeUatTest.theEighteenKeysAtTheSideAsTheFourteen 0.1 s |
| LS-32 | 通过 | CandidateMenuUatTest.inLandscapeTheWordCardIsTwoColumnsWithLinesUnderIt 0.2 s；CandidateMenuUatTest.inLandscapeAMenuOfNoCardHasItsScrollbarAsBefore 0.1 s；CandidateMenuUatTest.onTheFloatingKeyboardTheWordCardIsOneColumn 0.1 s；CardNavTest.twoColumnsForACardDockedInLandscapeAlone 0.0 s |
| LS-33 | 通过 | WideScreenUatTest.anUnfoldedFoldableUprightIsLaidOutTurned 0.0 s；WideScreenUatTest.theUnfoldedFoldableTurnedIsAsHigh 0.0 s；WideScreenUatTest.theExpandedCandidatesTakeTheTurnedColumnsUpright 0.0 s |
| LS-34 | 通过 | FoldableUatTest.theOuterScreenHasNoSideArea 0.0 s；FoldableUatTest.aPhoneOnItsSideSplitsWithoutASideArea 0.0 s；WideScreenUatTest.theOuterScreenIsAPhoneUprightAsBefore 0.0 s；WideScreenUatTest.theOuterScreensExpandedCandidatesTakeTheUprightColumns 0.0 s |
| LS-36 | 通过 | WideScreenUatTest.aTabletUprightIsTurnedAndSplits 0.0 s；WideScreenUatTest.justNarrowerIsUpright 0.0 s；WideScreenUatTest.sixHundredWideIsTurned 0.0 s |
| LS-37 | 通过 | WideScreenUatTest.theSettingsPreviewInHalfASplitScreenIsTheDisplays 0.0 s；KeyboardScreensTest.eachScreenIsLandscapeAsWideAsItIs 0.0 s |
| LS-38 | 通过 | WideScreenUatTest.theLowKeysMarksAndTheCardAsTurned 0.0 s |
| LS-39 | 通过 | KeyboardStyleUatTest.notSetTurnedSplits 0.0 s；KeyboardStyleUatTest.notSetUprightIsWhole 0.0 s |
| LS-40 | 通过 | KeyboardStyleUatTest.turnedFloatingUprightDockedEachItsOwn 0.0 s；KeyboardStyleUatTest.uprightDockedWhereTurnedFloats 0.0 s；KeyboardStyleUatTest.theOtherShapesStyleMakesNothingAnew 0.0 s |
| LS-41 | 通过 | KeyboardStyleUatTest.turnedOneHandedAtTheSideRememberedAndBackToSplit 0.0 s |
| LS-42 | 通过 | KeyboardStyleUatTest.floatingFromThePanelIsTheTurnedOnesAndDocksBackToSplit 0.1 s；KeyboardStyleUatTest.afterATurnTheTurnedShapeIsTheOneWrittenAndMadeAnewOnce 0.1 s；KeyboardStyleUatTest.turnedBeforeTheViewIsMadeAnewThePanelWritesTheBuiltShape 0.0 s；KeyboardStylesTest.theKeyboardsToggleWritesItsShapeOnlyBothKeys 0.0 s |
| LS-43 | 通过 | KeyboardStyleUatTest.splitToOneHandedAndBackKeepsWhatIsTyped 0.1 s |
| LS-45 | 通过 | KeyboardStyleUatTest.slidingDownAsTheScreenTurnsDocksTheShapeItWasMadeOn 0.1 s；KeyboardStylesTest.aViewMadeOnTheOtherShapeWritesThatOne 0.0 s |
| LS-46 | 通过 | KeyboardStylesTest.notSetTurnedUnder600IsNormal 0.0 s；KeyboardStylesTest.notSetTurnedFrom600Splits 0.0 s |
| LS-47 | 通过 | ImeRoomViewTest.theAppKeeps120dpUnderTheBar 0.1 s；ImeRoomViewTest.theBarsInsetsComingWorkTheKeysOutAgain 0.1 s；KeyboardHeightCapTest.whereTheFloorBindsTheKeysGiveWay 0.0 s |
| LS-48 | 通过 | LandscapeUatTest.tallestLeavesTheApp120dp 0.1 s；ImeRoomViewTest.theAppKeeps120dpUnderTheBar 0.1 s |
| LS-49 | 通过 | WideScreenUatTest.anUnfoldedFoldableUprightIsLaidOutTurned 0.0 s；WideScreenUatTest.theUnfoldedFoldableTurnedIsAsHigh 0.0 s；WideScreenUatTest.aTabletUprightIsTurnedAndSplits 0.0 s；KeyboardScreensTest.aLargeScreenIsTheDisplaysShortSideNotTheWindows 0.0 s；KeyboardAreaTest.aTabletAShortSideOver600IsLargeWhicheverWayHeld 0.0 s |
| LS-50 | 通过 | ImeRoomViewTest.aSmallPhonesZhuyinKeepsItsFiveRows 0.2 s；LowLandscapeScreenshotTest.thePanelsAtTheFloor 0.6 s；LowLandscapeScreenshotTest.zhuyinsFiveRowsOf36 0.1 s；ImeRoomTest.flushAndFullScreenAndASideBar 0.0 s；KeyboardHeightCapTest.theRowsWinOverTheFloor 0.0 s |
| LS-52 | 通过 | FilterBarUatTest.inLandscapeTheBarIsUnderTheListAndTheKeysAcrossThePage 0.1 s |
| LS-53 | 通过 | KeyShortcutsPageScreenshotTest.theLargestFont 1.6 s；KeyShortcutsPageScreenshotTest.landscape 0.3 s；RareCharsCardsUatTest.theCardsAtNight 0.6 s；RareCharsCardsUatTest.theCardsInTheLargestFont 0.2 s；RareCharsCardsUatTest.theCardsOnTheSide 0.2 s；SettingsCardsLayoutTest.onItsSide 0.3 s |
| LS-54 | 通过 | LandscapeUatTest.clipboardsTabsAtTheSideAndAFavouritePastes 0.1 s；ClipboardFavoritesUatTest.oneHandedTheBarHoldsBothTabsAndTheTrash 0.2 s |
| LS-55 | 通过 | ImeRoomViewTest.aNewViewsFirstFrameIsItsLast 0.1 s |
| LS-58 | 通过 | LandscapeUatTest.theKeyboardsWindowGoesUnderACutout 0.0 s |
| LS-59 | 通过 | KeyboardScreensTest.turnedTheKeysKeepClearOfTheCutoutsStrip 0.0 s |
| LS-60 | 通过 | FoldableUatTest.aPadBesideTheNineKeysTypesAsTheNumberPad 0.1 s；FoldableUatTest.theSideAreaStartsAfterTheSideMargin 0.1 s；FoldableUatTest.panelsStayDockedWithoutAPad 0.0 s |
| LS-61 | 通过 | FoldableUatTest.halfTypedPinyinStaysThroughAFoldAndAnUnfold 0.1 s；FoldableUatTest.anAppRemadeForTheFoldKeepsTheCodeForItsSameField 0.1 s；FoldableUatTest.aFoldToAScreenOfAnotherDensityKeepsTheCode 0.1 s |
| LS-62 | 通过 | FoldableUatTest.aKeyHeldThroughAFoldTypesNothing 0.1 s；FoldableUatTest.aLongPressPopupUpThroughAFoldIsCancelled 0.1 s；FoldableUatTest.anEmojiTonePickerUpThroughAFoldIsCancelled 0.1 s；FoldableUatTest.theCandidateMenuUpThroughAFoldCloses 0.1 s；FoldableUatTest.expandedCandidatesThroughAFoldClose 0.1 s |
| LS-63 | 通过 | FoldableUatTest.theSwapButtonMovesTheKeysAndThePadTogether 0.0 s |
| LS-64 | 通过 | FoldableUatTest.columnsCentreTheNineKeys 0.0 s；FoldableUatTest.theSideAreaStartsAfterTheSideMargin 0.1 s |
| LS-65 | 通过 | FoldableUatTest.noneAndFullLeaveNoSideArea 0.1 s |
| LS-66 | 通过 | FoldableUatTest.noneAndFullLeaveNoSideArea 0.1 s |
| LS-67 | 通过 | FoldableUatTest.oneHandedOrFloatingHasNoSideArea 0.1 s |
| LS-72 | 通过 | FoldableUatTest.theOuterScreenHasNoSideArea 0.0 s；FoldableUatTest.aPhoneOnItsSideSplitsWithoutASideArea 0.0 s；FoldableUatTest.aTabletTurnedIsLarge 0.1 s |
| LS-78 | 通过 | FoldableUatTest.theSideAreaStartsAfterTheSideMargin 0.1 s |
| MN-01 | 通过 | BarUatTest.noticeAboveKeysTapAndTimeout 0.1 s |
| MN-02 | 通过 | MotionNoticeUatTest.habitsOffAndOnEachSaidTheNewInTheOldsPlace 4.6 s |
| MN-03 | 通过 | MotionNoticeUatTest.floatingAtTheTopTheNoticeGoesBelow 0.1 s；MotionNoticeUatTest.floatingAtTheLeftTheNoticeGoesRight 0.1 s |
| MN-04 | 通过 | MotionNoticeUatTest.clipboardDeleteUndoneOnTheNoticeInEitherTheme 1.2 s；UndoChipTest.aNoticeWithUndoIsAsTallAsOneThatOnlySays 0.0 s |
| MN-10 | 通过 | MotionNoticeUatTest.theDockedHandleUnderOrOverTheKeysTheKeysAsTall 0.3 s |
| MN-11 | 通过 | MotionNoticeUatTest.aLongPressOnTheHandleLetsItFloatUnderTheFinger 0.3 s |
| MN-12 | 通过 | MotionNoticeUatTest.oneHandedTheHandleAsWideAsTheKeyboard 0.1 s |
| MN-20 | 通过 | BarUatTest.aRoomyBarsToolbarIsNotSqueezed 0.1 s；BarUatTest.candidateTextSizeChangesBarNotKeys 0.8 s |
| MN-21 | 通过 | MotionNoticeUatTest.landscapeLargestCandidatesStillLeaveTheApp120dp 0.1 s |
| MN-22 | 通过 | SettingsPagesUatTest.thePreviewsBarFollowsTheCandidateSizeOnThePage 0.2 s |
| MN-23 | 通过 | BarUatTest.candidateSpacingFollowsTextSize 0.1 s |
| MN-24 | 通过 | KotlinHostHandwritingTest.theHandwritingNoticeNotSeenIsToldAtTheNextStart 0.1 s |
| MN-25 | 通过 | KotlinHostHandwritingTest.bothHandwritingNoticesAreToldEachOnce 0.1 s |
| MN-26 | 通过 | UndoChipTest.aLongerTimeoutAskedOfTheSystemIsKept 0.0 s；ToastTest.aToastGoesAfterItsTime 0.0 s；ToastTest.aLongerTimeoutAskedForIsKept 0.0 s；ToastTest.theNewestTakesThePlaceOfOneShown 0.0 s |
| MN-27 | 通过 | SkinImportUatTest.aSkinsPressShrinkComesOverOnBackspace 0.2 s |
| MN-28 | 通过 | PetUatTest.thePetChangesWithEachKindOfKey 0.2 s |
| MN-29 | 通过 | PetUatTest.thePetStandsStillWithKeyboardMotionOff 0.1 s |
| MN-30 | 通过 | PetUatTest.aBarPetLeavesItsWidthToTheCandidates 0.2 s |
| MN-32 | 通过 | PetUatTest.thePetGoesWithTheBoardAndABrokenPetIsLeftOut 0.3 s |
| MN-33 | 通过 | PetUatTest.thePetStillPlaysAfterTheSystemsDarkModeSwitches 0.2 s |
| MN-34 | 通过 | PetAboveUatTest.itStandsOnTheKeyboardsTopEdgeTakingOnlyItsDrawnPixels 0.1 s |
| MN-35 | 通过 | PetAboveUatTest.aTapRunsWhatTheUserSetButNotRightAfterAKey 0.1 s；PetAboveUatTest.aTapSetToCopyCopiesNoPassword 0.2 s |
| MN-36 | 通过 | PetAboveUatTest.aScreenReaderTapsAndMovesItBackAndFadedFindsNothing 0.1 s；PetAboveUatTest.heldItIsDraggedAndStaysWhereLetGo 0.2 s |
| MN-37 | 通过 | PetAboveUatTest.theCursorUnderItFadesItAndTheAppGetsTheTouches 0.3 s |
| MN-38 | 通过 | PopupOverridesFragmentTest$PetActions.theCardIsOnWhereverThePetStands 0.4 s；PetAboveUatTest.shortOfRoomOrTurnedOffItSitsAtTheBarsEnd 0.2 s；PetAboveUatTest.draggedOutOfItsSunkPlaceInLandscapeItShrinksAtTheBarsEndThoughSetDownSlowly 0.2 s |
| MN-39 | 通过 | PetAboveUatTest.withNothingPinnedAtTheRightTheIdleBarsMiddleStillMakesWayForTheSunkPet 0.1 s；PetAboveUatTest.sunkIntoTheBarsStartTheWordsAndTheIdleMiddleBeginPastIt 0.1 s；PetAboveUatTest.sunkIntoTheBarsEndItStandsInsideTheEndButtonWhichStays 0.2 s |
| MN-41 | 通过 | PetUatTest.aCornersPetTakesTheGesturesSetOnItsDrawnCellsOnly 0.1 s；PetUatTest.withNoGestureSetEveryPetIsDecorationOverTheKeys 0.1 s；PetUatTest.theBarsEndPetTakesATouchOnlyWithAGestureSet 0.1 s；PetUatTest.whileTheKeysTakeHandwritingACornersPetTakesNoTouch 0.1 s；PetUatTest.aScreenReaderFindsTheCornersPetOnABoardThatWritesNothing 0.1 s；PetUatTest.rightAfterATouchThatTypedNothingThePetTakesNone 0.1 s；PetUatTest.aSecondFingerOnThePetRunsNothing 0.1 s；PetUatTest.aTapWaitingForASecondIsDroppedWithTheKeysItWasMadeOn 0.2 s；PetUatTest.aTapWaitingForASecondRunsBeforeTheKeyTypedMeanwhile 0.2 s |
| PAN-01 | 通过 | KeyboardUatTest.numberPadAndBack 0.1 s |
| PAN-02 | 通过 | PanelUatTest.numberAndPhoneFieldsOpenTheNumberPad 0.1 s |
| PAN-03 | 通过 | PanelUatTest.numberPadSymbolsKeyOpensThePanel 0.1 s |
| PAN-04 | 通过 | PanelUatTest.symbolPanelTypesAndCloses 0.1 s |
| PAN-05 | 通过 | PanelUatTest.lockedPanelStaysForSeveral 0.1 s |
| PAN-07 | 通过 | PanelUatTest.recentHasTheLastSymbolFirst 0.1 s |
| PAN-08 | 通过 | PanelUatTest.panelsNumbersKeyAndBack 0.1 s |
| PAN-09 | 通过 | PanelUatTest.emojiPanelTabsAndTyping 0.1 s |
| PAN-10 | 通过 | PanelUatTest.theDefaultSkinTone 0.1 s |
| PAN-11 | 通过 | PanelUatTest.emojiPanelBackToLetters 0.1 s |
| PAN-12 | 通过 | PanelUatTest.emojiSearchByPinyin 0.1 s |
| PAN-14 | 通过 | PanelUatTest.numberPadSpaceSlidesTheCursor 0.1 s |
| PAN-15 | 通过 | PanelUatTest.ownFieldsKeepNoRecentEmoji 0.1 s |
| PAN-16 | 通过 | FieldPadUatTest.phoneDateAndTimeFieldsGetTheFullPad 0.1 s |
| PAN-17 | 通过 | FieldPadUatTest.phoneDateAndTimeFieldsGetTheFullPad 0.1 s |
| PAN-18 | 通过 | FieldPadUatTest.pinFieldsGetTheFullPad 0.0 s |
| PAN-19 | 通过 | FieldPadUatTest.everyNumberFieldGetsTheFullPadItsMinusSent 0.1 s |
| PAN-20 | 通过 | FieldPadUatTest.leavingANumberFieldGoesBackToTheLetters 0.1 s |
| PAN-21 | 通过 | PanelUatTest.aSymbolHeldShowsItsBubble 0.1 s |
| PAN-24 | 通过 | SmallBoardsSceneGesturesTest.thePickersFullStopShowsWhatItTypes 0.1 s；SmallBoardsSceneGesturesTest.thePickersFullStopTypesNothingBeforeTheMarksAreKnown 0.1 s |
| PAN-25 | 通过 | PanelKeysUatTest.slotsAndMarks 0.5 s；PanelKeysUatTest.theSearchsSlotsAreItsQuerys 0.1 s |
| PAN-26 | 通过 | PanelKeysUatTest.punctuationLongPress 0.2 s |
| PAN-27 | 通过 | PanelKeysUatTest.aPasswordIsNotCopiedFromAPanel 0.2 s |
| PAN-28 | 通过 | PanelKeysUatTest.actionLongPressesEverywhere 0.1 s；PanelKeysUatTest.numberPadsSpaceHeldAsTheLetters 0.1 s；ScrollColumnMenuTest.aHeldItemsMenuStaysAfterTheLiftAndMovesToTheFrontUndone 0.1 s；ScrollColumnMenuTest.theNumberPadsColumnHasTheSameMenu 0.1 s |
| PAN-29 | 通过 | PanelUatTest.thePanelOpensOnTheRecentlyUsedTillACategoryIsPicked 0.1 s；PanelUatTest.theCategoryPickedIsKeptForTheNextStart 0.2 s；PickerDataTest.everySymbolCategoryIsFoundAgainByItsId 0.0 s；PickerDataTest.theEnglishTabHasNoDigitsButTheEnglishCommaAndFullStop 0.0 s |
| PAN-30 | 通过 | PanelUatTest.aBracketFromThePanelGoesInPairedAndBackspaceTakesBoth 0.1 s；AutoPairsTest.theSymbolPanelsBracketsPairEach 0.0 s |
| PAN-31 | 通过 | PanelUatTest.theClosingOneFromThePanelStepsOverTheOnePutIn 0.1 s |
| PAN-32 | 通过 | PanelUatTest.inAPhoneNumbersFieldThePadsBracketsAreAlone 0.1 s |
| PAN-33 | 通过 | PanelUatTest.offOrInAPasswordThePanelsBracketIsAlone 0.1 s |
| PAN-34 | 通过 | PanelUatTest.inAnAddressTheKeysClosingOneStepsOverThePanels 0.1 s |
| PAN-35 | 通过 | FieldPadUatTest.everyNumberFieldGetsTheFullPadItsMinusSent 0.1 s |
| PAN-36 | 通过 | NumberColumnTest.theFullPadsColumnShowsTheOperatorsFirst 0.1 s；NumberColumnTest.aTapTypesAsThePadsKeysDid 0.1 s；NumberColumnTest.anotherFieldShowsTheColumnFromItsStart 0.1 s；NumberColumnTest.aNumberKeyboardKeptForLaterOpensFromItsStartInAnotherField 0.1 s；NumberColumnTest.aFieldRestartedKeepsWhereTheColumnWas 0.1 s；NumberColumnTest.theSameFieldLeftAndComeBackToKeepsWhereTheColumnWas 0.1 s；ScrollColumnMenuTest.theNineKeysColumnStaysPutThrough123AndBack 0.1 s；ScrollColumnMenuTest.aListEditedInPlaceKeepsItsPlace 0.1 s；ScrollColumnMenuTest.punctuationSwitchedUnderAHeldItemKeepsItsTap 0.1 s；FieldTrackTest.aFieldIsTheSameByItsEditorInfoOrItsViewAppAndTraitsOrARestartAlike 0.0 s |
| PAN-37 | 通过 | NumberColumnTest.aTapTypesAsThePadsKeysDid 0.1 s；NumberColumnTest.aPlusIsThePadsKey 0.0 s；NumberColumnTest.aFingerOnTheColumnAndOneOnAKeyEachType 0.2 s；NumberColumnTest.twoFingersOnTheColumnTypeNothing 0.1 s；NumberColumnTest.aSecondFingerOnTheColumnLeavesItsDragGoingOn 0.1 s |
| PAN-38 | 通过 | NumberColumnTest.theColumnSitsOnItsSlot 0.1 s |
| PAN-39 | 通过 | StickyNumbersUatTest.keptAcrossPlainFields 0.1 s；StickyNumbersUatTest.fieldsAskingForLettersGetThem 0.1 s；StickyNumbersUatTest.thisAppsOwnFieldsKeepItToo 0.0 s；StickyNumbersUatTest.thePanelOpenedFromItClosesAtTheNextField 0.1 s；StickyNumbersUatTest.aHardwareKeyboardIsAsHiding 0.1 s；StickyNumbersUatTest.theInputViewReplacedKeepsIt 0.1 s；StickyNumbersUatTest.anEmailFieldsNumbersStayThroughATurn 0.1 s |
| PAN-40 | 通过 | StickyNumbersUatTest.anIncognitoFieldIsPlain 0.1 s；StickyNumbersUatTest.backHiddenOtherAppOrFieldPadLetGo 0.1 s |
| PAN-41 | 通过 | StickyNumbersUatTest.aWebViewsRestartIsANewField 0.1 s |
| PAN-42 | 通过 | StickyNumbersUatTest.aLetterLayoutsPanelLockLocksNothing 0.1 s；StickyNumbersUatTest.theLockKeepsThroughHidingAndLetterFields 0.1 s；StickyNumbersUatTest.theLockLetsGo 0.1 s；StickyNumbersUatTest.held返回IsSaidAndShown 0.0 s；StickyNumbersUatTest.theHomeScreenOrASystemWindowBetweenKeepsTheLock 0.0 s；StickyNumbersUatTest.unlockedInAPlainFieldItIsKeptAsByThe123Key 0.1 s；StickyNumbersUatTest.lockedInAPhoneFieldTheLockShowsOpenInAnotherAppsPhoneField 0.1 s；CustomPanelTest.aNumberLayoutsOwnLockKeyStillLocks 0.1 s |
| PAN-43 | 通过 | StickyNumbersTest.theLockKeepsThroughHidingAndLetterFields 0.0 s |
| PAN-44 | 通过 | PickerCategoryShownTest.everyBuiltInPackShowsItsCategory 0.0 s；PickerCategoryShownTest.everyBuiltInColourThemeShowsItsCategoryAsTheAppWritesIt 0.0 s |
| PR-01 | 通过 | BackupUatTest.noNetwork 0.0 s |
| PR-02 | 通过 | BackupUatTest.noStorageContactsOrOtherPermissions 0.0 s |
| PR-03 | 通过 | KeyboardUatTest.passwordFieldTypesEnglishWithNumberRow 0.1 s |
| PR-04 | 通过 | HostCasesUatTest.leavingAPasswordFieldGoesBackToTheInputMethodBefore 0.2 s |
| PR-05 | 通过 | ToolbarSituationsUatTest.aPasswordsBarIsTheToolbarItsDigitsRowAButton 0.1 s；ToolbarSituationsUatTest.foldingAPasswordsToolbarLeavesTheUsersOwnOpen 0.1 s；ToolbarConfigTest.aPasswordsNumberRowIsTheToolbarsFirst 0.0 s |
| PR-07 | 通过 | PrivacyUatTest.aFieldThatAsksNotToLearnLearnsNothing 0.4 s |
| PR-08 | 通过 | ImeSwitchUatTest.aSensitiveClipIsShownAsDots 0.1 s |
| PR-10 | 通过 | BackupUatTest.aBackupRestoredReplacesSettingsAndPhrasesItsPunctuationTableDropped 0.5 s |
| PR-101 | 通过 | BackupPageUatTest.theOldFilesCutShortAreToldInADialogUnderTheirTitle 0.2 s；BackupPageUatTest.theOldFilesAreWrittenWholeWithThePageAway 0.2 s |
| PR-104 | 通过 | PortableRestoreTest.aTablesAutoSelectFromBeforeTopOnNextTopsAsItDid 0.0 s |
| PR-10a | 通过 | BackupUatTest.a032BackupOverAnImportOfTheNameOff 0.2 s |
| PR-10b | 通过 | BackupUatTest.thisBuildsBackupOverItsDictionaryTurnedOff 0.5 s |
| PR-12 | 通过 | BackupUatTest.aSensitiveClipboardEntryIsNotBackedUp 0.2 s |
| PR-15 | 通过 | OwnFieldUatTest.thisAppsOwnFieldLearnsNothing 0.1 s；OwnFieldUatTest.thisAppsOwnFieldKeepsNoRecentSymbolAndReadsNoSum 0.2 s |
| PR-16 | 通过 | OwnFieldEngineUatTest.whatWasDeletedInTheAppsOwnFieldIsNotTheTextBefore 0.5 s |
| PR-17 | 通过 | HabitsUatTest.offTheEntrySaysToRestoreAndTheRecentEmojiAreGoneTillOn 0.1 s；HabitsUatTest.theSwitchOnTopOfTheUserWordsIsTheSameAsInTheStatusArea 0.1 s；MotionNoticeUatTest.habitsOffAndOnEachSaidTheNewInTheOldsPlace 4.6 s；WordsUatTest.notUsingMyHabitsAsFreshlyInstalledButForWhatIsBlocked 0.4 s |
| PR-17a | 通过 | PrivacyUatTest.notUsingHabitsTheBaseDictionaryStillTypes 0.5 s |
| PR-17b | 通过 | EnginesBorrowedPhrasesTest.aSwitchOfTheHabitsOrThePhrasesReadAnewChangesTheBookThatDecides 0.0 s |
| PR-21 | 通过 | LearningControlTest.aClearOfAllTheRecordHoldsEmptiesIt 0.0 s；PrivacyUatTest.clearingTheLastHourForgetsItsPicksNotThePins 0.4 s |
| PR-25 | 通过 | PrivacyUatTest.aRestoreMergesAndIsTakenBack 0.8 s |
| PR-26 | 通过 | PrivacyUatTest.clearedThenRestoredFromThisInstallsBackupBringsNothingBack 0.5 s |
| PR-27 | 通过 | PrivacyUatTest.anAutomaticBackupOnTheFirstTypingDayDeleted 0.3 s |
| PR-32 | 通过 | PrivacyUatTest.aBlockInTheBackupWinsOverThePhonesPin 0.4 s |
| PR-39 | 通过 | BackupUatTest.noDocumentsProviderForTheFilesApp 0.0 s |
| PR-40 | 通过 | BackupUatTest.aBackupBringsPinyinsAndShuangpinsKeyboards 0.4 s |
| PR-42 | 通过 | KotlinHostTest.anUnreadableFileIsNeverWrittenOverAndTheUserIsTold 0.1 s；KotlinHostTest.filesNotSettledAreReadButNotWrittenAndTheUserIsTold 0.1 s；EngineBridgeTest.theKeyboardsPinIsRefusedWhereTheFileWouldBeLost 0.0 s；EngineBridgeTest.theKeyboardsPinIsRefusedWhereDataIsNotSettled 0.0 s；UserDataManagerTest.aBackupAndARestoreAreRefusedWhileNotSettled 0.0 s；ThemeFilesManagerTest.themesNotSettledAreNotWritten 0.0 s；PhraseBookTest.aRefusedSaveTakesNoEffect 0.0 s |
| PR-44 | 通过 | BackupUatTest.aBackupBringsTheAddressListsAndWhatTheyLearned 0.4 s |
| PR-45 | 通过 | BackupUatTest.aLearningBackupBringsWhatTheAddressBarLearned 0.1 s |
| PR-46 | 通过 | BackupUatTest.aSettingsBackupsAddressesMergeWithThePhones 0.5 s |
| PR-49 | 通过 | PrivacyUatTest.aBackupTakesAWholeSentenceUsedTwiceNotOnce 1.7 s |
| PR-50 | 通过 | UserDataManagerTest.aBackupBiggerThanTheRoomLeftStopsAsItIsUnpacked 0.0 s |
| PR-52 | 通过 | UserDataManagerTest.aBackupOfTooManyEntriesStopsAsItIsUnpacked 0.0 s；UserDataManagerTest.aFileWithoutTheMetadataIsRefusedAndNothingChanges 0.0 s；BackupEntriesTest.aBackupOfTooManyEntriesIsRefusedBeforeAnyIsUnpacked 0.0 s；BackupEntriesTest.aFileIsCopiedOnlyIfAZipOfSizeAndRoomAndReadByItsEndRecord 0.4 s；BackupEntriesTest.aFullFieldIsReadFromZip64OnlyWhereItsRecordIsThereAndHolds 0.0 s |
| PR-53 | 通过 | AppPrefsTest.theOneHandedSideRememberedIsKeptAfterAnImport 0.5 s |
| PR-54 | 通过 | CandidateMenuUatTest.aFieldThatLearnsNothingHasTheCardAndNoLines 0.1 s |
| PR-55 | 通过 | KotlinHostHandwritingTest.zeroSixsHandwritingInputMethodMovesOntoTheToolbarAndTheUserIsToldOnce 0.1 s；HandwritingRetireTest.eachGroupWithoutHandwriting 0.0 s |
| PR-56 | 通过 | KotlinHostHandwritingTest.zeroSixsHandwritingInputMethodMovesOntoTheToolbarAndTheUserIsToldOnce 0.1 s；AppPrefsTest.zeroSixsKeyHandwritingIsOffWithTheToolbarsHandwritingPinned 0.0 s；HandwritingRetireTest.eachGroupWithoutHandwriting 0.0 s |
| PR-57 | 通过 | KotlinHostHandwritingTest.aRestoredBackupsHandwritingIsRetiredAsAnUpgradesIs 0.0 s |
| PR-58 | 通过 | KotlinHostHandwritingTest.zeroSixsTraditionalHandwritingIsPinyinsWhereItTookItsPlace 0.1 s；HandwritingRetireTest.traditionalHandwritingGoesToPinyinWhereItTookHandwritingsPlace 0.0 s |
| PR-59 | 通过 | KeyboardStyleMigrationAppTest.onTheWideScreenTheLandscapeOneIsNotWritten 0.0 s；KeyboardStyleMigrationAppTest.alwaysSplitFloatingIsFloatingOverSplitBothWays 0.0 s；KeyboardStyleMigrationAppTest.onlyOnceAndAStyleStoredIsKept 0.0 s；KeyboardStyleTest.from060EachShapeAsItShowed 0.0 s；KeyboardStyleTest.from060FloatingOverWhatShowedDocked 0.0 s |
| PR-61 | 通过 | KeyboardAreaTest.aPhoneTurnedAsksForFourRowsOf48 0.0 s；KeyboardSizesTest.floatingKeepsThePercentOf060 0.0 s |
| PR-62 | 通过 | BackupUatTest.aBackupRestoredReplacesSettingsAndPhrasesItsPunctuationTableDropped 0.5 s；PunctuationRestoreTest.aRestoredPunctuationTableIsDropped 0.3 s |
| PR-63 | 通过 | ThemeSeparatorMigrationTest.thePacksRestoredFromABackupOfBeforeAreGivenItAtTheNextStart 0.3 s；ThemeSeparatorMigrationTest.aRestoreOfABackupOfBefore061RecordsItsPacks 1.1 s |
| PR-64 | 通过 | BackupLayoutsTest.theLayoutsGoWithABackupAndAreLaidOverThePhones 0.3 s；BackupLayoutsTest.aBackupWithoutLayoutsLeavesThePhonesAndOneForgedIsNotTakenAsItSays 0.3 s；BackupLayoutsTest.aRestoreWhoseLayoutsFailIsNotFailedForThem 0.3 s |
| PR-68 | 通过 | ThemeLayoutsToListTest.aBackupOf060sPacksIsListedAtTheStartAfterItsRestoreItsChoicesSwitched 1.2 s；ThemeLayoutsToListTest.aRestoreOf061sPacksListsThemAndChoosesNone 0.2 s；ThemeLayoutsToListTest.onePackImportedUntickedIsRecordedNotListed 0.1 s；ThemeLayoutsToListTest.aRestoreAsTheStartListsDropsItsSwitchOnlyPastItsChecks 0.9 s；ThemeLayoutsToListTest.aRestoreWaitsForASwitchBegunBeforeIt 0.4 s |
| PR-69 | 通过 | BackupFavoritesTest.theFavouritesGoInTheBackupTheSensitiveOnesNot 0.0 s |
| PR-70 | 通过 | BackupFavoritesTest.aRestoreReplaces最近AndMergesTheFavouritesThePhonesSensitiveOnesKept 0.2 s；BackupFavoritesTest.anOlderBackupsPinIsAFavouriteBesideThePhones 0.2 s；BackupFavoritesTest.aDirectoryWhereTheFavouritesAreKeptIsMovedOutOfTheWay 0.3 s；BackupFavoritesTest.aLibraryUnopenableForNowFailsTheRestoreBeforeAnythingIsReplaced 0.0 s；BackupFavoritesTest.aCorruptLibraryIsRestoredOver 0.1 s；BackupFavoritesTest.theFavouritesKeptAtARestoreNeverGoInABackupNorComeFromOne 0.1 s；BackupFavoritesTest.aRestoreNotYetOpenedKeepsItsPhonesFavouritesThroughTheNext 0.3 s |
| PR-72 | 通过 | ClearRecentTableWordsTest.theWordsATableRememberedMeanwhileGoAndOlderOnesStay 0.0 s |
| PR-73 | 通过 | KotlinHostTest.aZeroFourBackupsNineKeysPinyinIsDroppedFromTheList 0.1 s |
| PR-74 | 通过 | DemoteLogTest.anOlderBuildKeepsThemAsTheyAre 0.0 s；BackupMergeTest.demotionsMergeAsAUnionPinsAndBlocksWinning 0.0 s |
| PR-76 | 通过 | EngineBridgeTest$Made.whatTheEngineCouldNotReadOrWriteIsSaidInItsOwnWords 0.0 s；EnginesBackupTest.aStashThatDoesNotReadIsSetAside 0.0 s；EnginesBackupTest.anOldBuildsFilesAreSetAsideUnread 0.0 s |
| PR-82 | 通过 | BackupPageUatTest.anEmptyFileIsRefusedBeforeTheConfirmation 0.2 s；BackupPageUatTest.aPickedFileMaybeDamagedIsToldInADialog 0.1 s；BackupPageUatTest.withThePageAwayItIsFirstInTheToast 0.3 s |
| PY-01 | 通过 | PinyinUatTest.spaceCommitsTheFirstSentence 0.2 s；HostReplayUatTest.spaceCommitsTheFirstSentence 0.3 s |
| PY-02 | 通过 | PinyinUatTest.aWholeSentence 0.3 s；HostReplayUatTest.aWholeSentence 0.4 s |
| PY-03 | 通过 | PinyinUatTest.theFirstHalfPickedTheRestStillOffered 0.2 s |
| PY-04 | 通过 | PinyinUatTest.anotherCandidateCommitsThatOne 0.2 s |
| PY-05 | 通过 | PinyinUatTest.backspaceDeletesTheLastLetter 0.2 s |
| PY-06 | 通过 | PinyinUatTest.anApostropheSeparatesSyllables 0.2 s |
| PY-07 | 通过 | PinyinUatTest.initials 0.3 s |
| PY-09 | 通过 | PinyinUatTest.aWordTypedTwiceInFullGoesThirdUnderItsInitials 0.8 s；PinyinUatTest.aWordUsedUnderTheInitialsStaysFirstThere 0.4 s；PinyinUatTest.aWordTypedTwiceInFullGoesThirdUnderPartsOfItToo 0.5 s |
| PY-09b | 通过 | PinyinUatTest.aWordCorrectedToUnderTheInitialsIsNoLowerThanSecondInFullTillItExpires 0.9 s |
| PY-09c | 通过 | PinyinUatTest.aPinGoesFirstAndTheLiftedWordAPlaceDown 0.4 s |
| PY-09d | 通过 | PinyinUatTest.whyItIsHereTellsTheLiftAndTheFloor 0.5 s |
| PY-10 | 通过 | PinyinUatTest.theWordsBeforeChooseTheWord 0.7 s |
| PY-100 | 通过 | KeyboardHalvesUatTest.tappedOnTheLettersOfNihaoTheStripStartsWithNi 0.3 s |
| PY-101 | 通过 | KeyboardHalvesUatTest.tappedOnTheLettersOfBuhaoTheStripStartsWithBu 0.2 s |
| PY-102 | 通过 | Keys14UatTest.whereTheKeysWereTappedIsNotLearnedAndQuickInputGetsTheLetter 0.8 s |
| PY-103 | 通过 | StrokeFilterUatTest.xiThenFourStrokesOfXi 0.1 s |
| PY-104 | 通过 | StrokeFilterUatTest.haoThenADotThenBackspace 0.2 s |
| PY-105 | 通过 | ImKeyboardsUatTest.pinyinsEighteenKeysShowTheGroupsAndSendTheirOwnCodes 0.1 s；GroupedKeyboardTest.talkBackReadsAGroupLetterByLetterWithItsCorner 0.0 s |
| PY-106 | 通过 | PhraseUatTest.aWholeSentenceTypedThreeTimesGoesOnAfterItsStart 0.7 s；PhraseUatTest.aPhraseTurnedOffOrDeletedIsNoLongerOffered 1.1 s |
| PY-107 | 通过 | PhraseUatTest.piecesCommittedApartAreNoPhrase 0.3 s |
| PY-108 | 通过 | PhraseUatTest.noPhraseWhereNothingIsLearnedAndOneInATable 0.6 s |
| PY-109 | 通过 | PinyinUatTest.aNeutralToneTypedOrNotPutsTheWordFirst 2.7 s |
| PY-11 | 通过 | PinyinUatTest.aChatsBoxSentStillGivesTheWordsBefore 0.2 s |
| PY-110 | 通过 | CandidateReadingsUatTest.portrait 0.2 s；CandidateReadingsUatTest.landscape 0.3 s；ToneTableTest.aWordsNeutralToneIsItsCharactersOwn 0.0 s；PinyinUatTest.aReadingIsInItsCharactersOwnTones 0.5 s |
| PY-111 | 通过 | CandidateHintsUatTest.portrait 0.3 s；CandidateHintsUatTest.landscape 0.1 s；CandidateHintsUatTest.theFloatingWindowsCandidatesAreOneHeightHintedOrNot 0.0 s；GridReadingWidthTest.aWordWithReadingsIsMeasuredAsItIsDrawnInEachStyle 0.0 s；CandidateBarHeightTest.aHintsReadingFillsTheRoomBetweenItsBounds 0.0 s；CandidateReadingsTest.aHintIsOneReadingACharacterWithItsTones 0.0 s；CandidateReadingsTest.aHintOfACharactersSeveralReadingsIsTheOneItHasThere 0.0 s；EnginesReadingsTest.offShowsNoneButTheHintsAboveTheCandidates 0.0 s；EnginesReadingsTest.aPolyphoneFoundByItsPartsOrStrokesIsReadOnceAbove 0.0 s；PolyphoneReadingUatTest.aPolyphoneIsReadOnceAboveAsItsWordHasIt 1.9 s |
| PY-112 | 通过 | ZhuyinShortcutsUatTest.dachensKeysTakeTheFullKeyboardsShortcutsByPlace 0.1 s；ZhuyinKeyboardTest.theSymbolKeysAreNamedForTheirShortcuts 0.0 s |
| PY-113 | 通过 | StrokeFilterTest.readingsAndLookupsOfAKeptCandidateAreOfItsOwnPlace 0.0 s；EnginesReadingsTest.eachCandidateIsReadAsTyped 0.0 s；EnginesReadingsTest.aCharacterOfTwoReadingsIsReadAsTypedThroughFullPinyinsWrappers 0.0 s |
| PY-115 | 通过 | AsideBlockUatTest.anEmojiAndACharacterByStrokesAreBlockedFromTheKeyboard 0.7 s |
| PY-117 | 通过 | EnginesUserWordsTest.aLatinWordBlockedInPinyinStaysBlockedAfterARestartTillRestored 0.0 s；WordListsTest.aBlockedLatinWordReadsBackAsItsLetters 0.0 s |
| PY-118 | 通过 | CandidateReadingsTest.aHintOfACharactersSeveralReadingsIsTheOneItHasThere 0.0 s；CandidateReadingsTest.aPolyphoneInAWordIsReadAsTheWordHasIt 0.0 s；EnginesReadingsTest.aPolyphoneFoundByItsPartsOrStrokesIsReadOnceAbove 0.0 s；PolyphoneReadingUatTest.aPolyphoneIsReadOnceAboveAsItsWordHasIt 1.9 s |
| PY-119 | 通过 | FastTypingTest.fourteenKeysTwoFingersOnOneKeyTypeEachItsHalf 0.2 s |
| PY-12 | 通过 | PinyinUatTest.theLowLevelStillTypesASentence 0.3 s |
| PY-120 | 通过 | EnginesStrokeLookupChainTest.withoutAKeyPassedOnWhatWasCommittedIsTheContext 0.0 s；EnginesStrokeLookupChainTest.enterPassedOnToTheAppDropsWhatWasCommittedBefore 0.0 s |
| PY-121 | 通过 | CandidateReadingsUatTest.aCandidateOfNoReadingStandsOnItsNeighboursBaseline 0.1 s；ReadingBaselineTest.aGridCellOfNoReadingStandsOnItsNeighboursBaseline 0.0 s；ReadingBaselineTest.aFloatingCandidateOfNoReadingIsAsTallAndOnTheSameBaseline 0.0 s；CandidateReadingsTest.aCharacterOfNoKnownToneIsItsSyllableTonelessInPinyin 0.0 s；CandidateReadingsTest.aCharacterOfNoKnownToneIsLeftEmptyInZhuyin 0.0 s；CandidateReadingsTest.aCharacterReadByItsTextTakesASyllableOfKnownToneFirst 0.0 s；CandidateReadingsTest.aHintIsOneReadingACharacterWithItsTones 0.0 s；CandidateReadingsTest.aHintOfACharactersSeveralReadingsIsTheOneItHasThere 0.0 s；PinyinReadingUatTest.aCharacterOfNoKnownToneReadsToneless 0.9 s |
| PY-122 | 通过 | CodeInFieldUatTest.aTapInsideTheCodeMovesTheEnginesCursor 0.1 s |
| PY-123 | 通过 | CodeInFieldUatTest.aSelectionMadeInTheCodeLeavesItAsTextAndTheEngineReset 0.1 s |
| PY-124 | 通过 | CandidateMenuUatTest.aCharactersCardThatComesAfterAnotherMenuIsUpIsLeft 0.1 s；CandidateMenuUatTest.aHeldWordShowsItsReadingThenItsCardAndEachCharacters 0.1 s；CandidateMenuUatTest.copyFromAWordCardAndFromItsCharacter 0.1 s；CandidateMenuUatTest.theSameFromTheExpandedGrid 0.2 s；CardNavTest.aWordOpensItsCharactersAndComesBack 0.0 s；WordCardTest.theWordsReadingAndEachCharactersAsTyped 0.0 s；EnginesWordCardTest.aWordsCardReadsItAsTheBarDoes 0.0 s；EnginesWordCardTest.theSameWordTypedAnyWayIsReadTheSame 0.0 s；WordCardUatTest.theExamplesReadAsTheDesignHasThem 0.7 s；WordCardUatTest.theCardReadsAsTheBarOnTheChatWordsAndTheMisreadings 13.2 s |
| PY-125 | 通过 | WordCardTest.theWordsReadingAndEachCharactersAsTyped 0.0 s；CharCardTest.theReadingACandidateHasItInFirst 0.0 s；EnginesWordCardTest.aPolyphoneIsReadAsItsWordHasItAndItsCardPutsThatFirst 0.0 s；WordCardUatTest.theExamplesReadAsTheDesignHasThem 0.7 s |
| PY-126 | 通过 | CandidateMenuUatTest.aHeldCharacterOpensToItsFullCard 0.1 s；CardNavTest.aCharacterOpensItsCard 0.0 s；WordCardTest.aCharactersLineItsReadingThenItsOthers 0.0 s；EnginesWordCardTest.aCharacterHasItsLineThenItsCard 0.0 s |
| PY-127 | 通过 | EnginesWordCardTest.aWordTypedByItsMisreadingIsReadItsTrueWay 0.0 s；WordCardUatTest.theExamplesReadAsTheDesignHasThem 0.7 s；WordCardUatTest.theCardReadsAsTheBarOnTheChatWordsAndTheMisreadings 13.2 s |
| PY-128 | 通过 | CandidateMenuUatTest.noReadingLineWhereTheEngineHasNoCard 0.1 s；WordCardTest.whatIsNoHanCharacterIsWrittenAsItIsAndHasNoRow 0.0 s；EnginesWordCardTest.noHanCharacterNoCard 0.0 s；EnginesWordCardTest.aPhrasesCharacterHeldBackStillHasItsRow 0.0 s；WordCardUatTest.theExamplesReadAsTheDesignHasThem 0.7 s |
| PY-129 | 通过 | CandidateMenuUatTest.aPredictionHasItsReadingLineOverItsLines 0.1 s；EnginesWordCardTest.aPredictionHasItsLineAsTheBarReadsIt 0.0 s |
| PY-130 | 通过 | WordCardTest.aToneNotKnownAndErhua 0.0 s；WordCardUatTest.theExamplesReadAsTheDesignHasThem 0.7 s |
| PY-131 | 通过 | EnginesWordCardTest.traditionalOutputHasItsCardItsCharactersAsShown 0.0 s；EnginesHandwritingReadingsTest.traditionalOutputsWrittenCharacterHasItsCardAsShown 0.0 s |
| PY-132 | 通过 | CandidateMenuUatTest.withTheCodeInTheFieldTheCardLeavesItAsItIs 0.1 s |
| PY-133 | 通过 | CandidateMenuUatTest.aLongCandidateHasItsReadingAloneWrapped 0.1 s；CardNavTest.aLongCandidatesLineOpensNothing 0.0 s；EnginesWordCardTest.moreThanEightHanCharactersHaveTheirLineAlone 0.0 s；EnginesWordCardTest.aLongTypedSentencesLineIsTheBarsAsFarAsItGoes 0.1 s |
| PY-134 | 通过 | BarUatTest.theCrossWithThePredictionsDropsThem 0.1 s |
| PY-135 | 通过 | StrokeFilterUatTest.keyiThenAHengPutsTwoCharactersAloneRightAfterTheFirst 1.8 s |
| PY-136 | 通过 | StrokeFilterTest.aMovedCandidatesOffersPinBlockReasonAndCardAreOfItsOwnPlace 0.0 s；StrokeFilterTest.theOrderIsMadeAgainAtEachStrokeAndBackspaceAndAPageTurnGoesOnFromIt 0.0 s |
| PY-137 | 通过 | NeighbourTouchTest.theHostHandsTheTouchToTheEngineWithTheKey 0.3 s；NeighbourSlipTest.fullPinyinReadsAKeyAsTheOneItWasTappedTowards 0.0 s；NeighbourSlipTest.aLegalSlipIsReadOnlyNearTheKeyMeant 0.0 s；PinyinSessionSlipTest.aWordReadThroughASlipIsLearnedUnderTheKeyMeant 0.0 s |
| PY-138 | 通过 | NeighbourSlipTest.consonantsAloneReadAsTypedWhereTappedInTheMiddle 0.0 s |
| PY-139 | 通过 | NeighbourSlipTest.withNoPlaceALegalSlipIsNotRead 0.0 s；PinyinSessionSlipTest.withNoPlaceAWordReadThroughASlipIsLearnedUnderTheKeyMeantToo 0.0 s；PinyinUatTest.pinyinTypedWrongStillGivesTheWord 0.3 s |
| PY-14 | 通过 | PinyinUatTest.pinyinTypedWrongStillGivesTheWord 0.3 s |
| PY-140 | 通过 | PinyinSessionSlipTest.aLegalSlipPickedIsLearnedUnderTheKeysMeantNotThoseTyped 0.0 s；PinyinSessionSlipTest.aLegalSlipPickedRaisesNothingUnderTheKeysTyped 0.0 s |
| PY-141 | 通过 | GroupedKeyboardTapTest.aTapCarriesWhereItFellAndTheKeysAroundIt 0.0 s；NeighbourSlipTest.theFourteenKeysReadAKeyAsTheOneNextToItAndWeighItsLetters 0.0 s；PinyinSessionSlipTest.onTheFourteenKeysTheKeyMeantIsLearnedAsItsCode 0.0 s |
| PY-142 | 通过 | GroupedKeyboardTapTest.everyGroupedKeyboardsTapCarriesTheKeysAroundItAsTheEngineReadsThem 0.0 s；NeighbourTouchTest.aGroupKeysTapGoesWithTheGroupsAroundItAsTheEngineReadsThem 0.3 s；NeighbourSlipTest.theEighteenKeysReadAKeyAsTheOneNextToIt 0.0 s |
| PY-144 | 通过 | CandidateMenuUatTest.aCharacterOfTheWordAndBackStayInTheSameWindow 0.2 s；CardNavTest.onlyOpeningTheLineGrowsTheWindowAnew 0.0 s；CardNavTest.aStepToTheCandidatesOtherSideGrowsTheWindowAnew 0.0 s |
| PY-145 | 通过 | FilterBarUatTest.theBarsKeysFilterByToneStrokeAndLoneCharactersThePageStaying 0.1 s；FilterBarUatTest.loneCharactersLastTillWhatIsTypedEndsTheKindChosenAfterIt 0.1 s；FilterBarUatTest.aTableHasStrokesAloneStrokeNoneAndEnglishNoBar 0.2 s |
| PY-146 | 通过 | FilterBarUatTest.aDragTurnsTheListATapPicksAndALongPressOpensTheMenu 0.1 s |
| PY-149 | 通过 | FilterBarUatTest.filteredAllAwayThePageSaysSoAndStaysForTheBarOrBackspaceToTakeItBack 0.1 s |
| PY-150 | 通过 | NeighbourTouchTest.dachensSymbolKeysGoWithTheSymbolKeysAround 0.2 s；NeighbourSlipTest.dachenReadsASymbolAsTheOneNextToIt 0.0 s；EnginesTest.shuangpinsEighteenKeysAndDachenReadASlipUnlessSlipsAreOff 0.0 s；PinyinSessionSlipTest.onDachenTheSymbolMeantIsLearnedAsItsCode 0.0 s |
| PY-151 | 通过 | NeighbourTouchTest.zhuyinsNineGroupKeysGoWithTheGroupKeysAround 0.3 s；NeighbourSlipTest.zhuyinsNineKeysReadAGroupAsTheOneNextToIt 0.0 s；EnginesTableSlipTest.zhuyinsNineKeysReadASlipUnlessSlipsAreOff 0.0 s |
| PY-152 | 通过 | GroupedKeyboard18Test.pinyinsTapGoesWithWhereItFellAndShuangpinsIsTheCodeAlone 0.0 s；NeighbourSlipPlaceTest.theFourteenKeysReadTheHalfOfTheKeySlippedToNearestTheTap 0.0 s；NeighbourSlipPlaceTest.theEighteenKeysReadTheHalfOfTheKeySlippedToNearestTheTap 0.0 s；NeighbourSlipPlaceTest.aSlipUpOrDownGoesByWhereAcrossTheKeyTheTapFell 0.0 s；NeighbourSlipTest.theEighteenKeysWeighTheLettersOfTheKeySlippedToByWhereTheTapFell 0.0 s；NeighbourSlipTest.aKeyOfOneLetterHasItsPlaceForASlipFromItAlone 0.0 s；EnginesImKeyboardsTest.pinyinsEighteenKeysTapsGoWithWhereTheyFell 0.0 s；KeyboardTapsTest.aPinyinEighteenKeysTapComesBackAsItsG18CodeAndPlace 0.0 s |
| PY-153 | 通过 | LayoutImportGroupedTest.theUatsGroupedLayoutsAreTheSeventeenKeysAndTheEighteenRearranged 0.0 s；CustomGroupsUatTest.theSeventeenKeysTypeNihaoByTheirOwnCodes 0.3 s |
| PY-154 | 通过 | GroupedKeyboardOwnGroupsTest.theEighteenKeysRearrangedAreDrawnAsWrittenAndTypedAsTheEighteenKeys 0.0 s；ImKeyboardsTest.aLayoutOfOnesOwnIsShownAsTheBuiltInOneItIsTypedAs 0.0 s；NineKeyLettersCustomTest.theBuiltInGroupsInAnotherOrderAreThatKeyboardAndItsRecord 0.0 s；KeyboardCustomTest.theBuiltInGroupsRearrangedAreTheBuiltInKeyboardOnEitherInputMethod 0.0 s |
| PY-155 | 通过 | KotlinHostOwnKeysTest.otherGroupsWhileTypingCommitTheCodeAtTheirFirstCode 0.0 s；KotlinHostOwnKeysTest.aBackspaceAfterOtherGroupsAreToldTakesFromTheCodeTyped 0.0 s；OwnKeysTurnChainTest.anotherGroupingShownWhileTypingTakesOverAtItsFirstKey 2.0 s；OwnKeysTurnTest.otherGroupsWaitForTheirFirstCodeAndCommitThen 0.0 s |
| PY-157 | 通过 | StrokeFilterTest.aCandidateGoneFromTheSessionUnderTheStrokesPutsNothingUpAndIsLookedForAgain 0.0 s；StrokeFilterTest.aCandidateTheSessionMovedUnderTheStrokesIsPickedAndPressedWhereItIsNow 0.0 s；StrokeFilterTest.aFilterThatReordersPastTheFirstPageLeavesATapTheCandidateTapped 0.0 s |
| PY-158 | 通过 | LatinOnKeysUatTest.chineseAndEnglishMixedOnEveryKeyboard 3.9 s |
| PY-159 | 通过 | LatinOnKeysUatTest.chineseAndEnglishMixedOnEveryKeyboard 3.9 s |
| PY-160 | 通过 | BarThemeTest.theBarDrawsAsFirstTheOneItIsToldLeads 1.2 s；DropPredictionsTest.theBarLeadsWithWhatSpaceTakes 0.0 s；TableWordLearningTest.aSpaceJustAfterATappedPredictionsNextRoundIsASpace 0.0 s；TableWordLearningTest.aSpaceTakesThePredictionShownOnlyWithTheSwitchOn 0.0 s；TableWordLearningTest.noSpaceAfterASelfCommitTakesAPrediction 0.0 s；PinyinSpacePicksTest.aSpaceTakesTheFirstPredictionShownOnlyWithTheSwitchOn 0.0 s；PinyinSpacePicksTest.aSpaceJustAfterATappedPredictionsNextRoundIsASpace 0.0 s；PinyinUatTest.aSpaceTakesThePredictionShownThenTypesASpace 0.2 s |
| PY-161 | 通过 | EnginesOlderFilesTest.anOldTonedZhuyinPinIsListedBesideItsPinAgainAndTakenOff 0.0 s；PinyinSessionZhuyinTest.aWordTypedWithAToneAndWithoutLearnsAsOne 0.0 s；PinyinSessionZhuyinTest.aTonedPickUndoesAndForgetsFromTheOneRecord 0.0 s；PinyinSessionZhuyinTest.anOldTonedRecordIsKeptButReadNoMore 0.0 s；PinyinSessionZhuyinTest.aWordLearnedFirstGivesWayToATypedToneItHasNot 0.0 s；PinyinSessionZhuyinTest.aPinGivesWayToATypedToneItHasNot 0.0 s |
| PY-162 | 通过 | EnginesPickingTest.whatAKeyShowsHangsOnTheTextBeforeAndTheKeysAlone 0.0 s |
| PY-163 | 通过 | Keys14UatTest.aSyllableTakenStillReadsTheFuzzyPairsOn 0.7 s |
| PY-164 | 通过 | FuzzyUatTest.aZhuyinInitialTakenReadsItsFuzzyPartner 0.5 s |
| PY-165 | 通过 | FuzzyUatTest.aZhuyinSymbolLongPressedReadsItsFuzzyPartner 0.5 s |
| PY-166 | 通过 | WordCardScrollUatTest.aWordCardScrolledToItsEndStillOpensARowOnTheFirstTap 0.1 s |
| PY-167 | 通过 | SyllableOrderUatTest.theBarListsTheCodeLinesThenTheLongerOnEveryKeyboard 0.5 s |
| PY-168 | 通过 | SyllableOrderUatTest.theBarListsTheCodeLinesThenTheLongerOnEveryKeyboard 0.5 s |
| PY-170 | 通过 | PinyinSessionLongTest.aSentenceAddedByHandIsSecondOnceThreeSyllablesAreTyped 0.0 s |
| PY-171 | 通过 | PinyinSessionLongTest.byInitialsAloneItTakesFour 0.0 s |
| PY-172 | 通过 | PinyinSessionLongTest.notWhereNothingIsLearnedNorBlocked 0.0 s |
| PY-173 | 通过 | PinyinSessionLongTest.importedOnesComeAfterTheUsersOwn 0.0 s；LongImportsUatTest.anImportedSentenceComesAfterThreeSyllablesOnDachenAndFourOnTheNineKeys 0.3 s |
| PY-174 | 通过 | PinyinSessionLongTest.pickedItCommitsWholeAndTwiceGoesFirst 0.0 s |
| PY-176 | 通过 | GroupedKeyboardTest.theKeyListsUIsChaiziOfTheKeyboardsSession 0.0 s；EnginesChaiziAllKeyboardsTest.theKeyListsUOnEachGroupedKeyboardStartsChaiziAndTheKeysFindTheParts 0.0 s；EnginesChaiziAllKeyboardsTest.withChaiziOffTheUIsTheLetter 0.0 s；ChaiziAllKeyboardsUatTest.niuniuniuAndShuishuishuiOnEveryGroupedKeyboard 3.4 s |
| PY-177 | 通过 | ChaiziAllKeyboardsUatTest.niuniuniuAndShuishuishuiOnEveryGroupedKeyboard 3.4 s |
| PY-178 | 通过 | EnginesChaiziGroupedEnterTest.enterPutsInUThenWhatItPutsInForTheSameKeysWithoutIt 0.0 s；EnginesChaiziGroupedEnterTest.aDictionaryWordAfterUIsLearnedWhatTheFallbackPutTogetherIsNotNorTheMarker 0.0 s；EnginesChaiziAllKeyboardsTest.enterPutsInUAndWhatItWouldOtherwiseNeverTheMarker 0.0 s；EnginesChaiziAllKeyboardsTest.backspaceTakesTheKeysThenTheUAndLeaves 0.0 s；EnginesChaiziAllKeyboardsTest.aUWhileTypingEndsTheInputAndGoesInAfterIt 0.0 s；EnginesChaiziAllKeyboardsTest.aSpaceOrDigitRightAfterUGoesInAfterIt 0.0 s；EnginesChaiziAllKeyboardsTest.aSyllableTakenOffTheBarKeepsThePartsSpeltWithIt 0.0 s |
| PY-179 | 通过 | PinyinSessionAbbreviationsTest.fullPinyinOffReadsNoWordByItsInitialsButTheLastSyllableBegun 0.0 s；AbbreviationsUatTest.offNoKeyboardOffersAWordByItsInitials 12.4 s |
| PY-18 | 通过 | PinyinUatTest.aWordOftenMisreadShowsItsReading 0.3 s |
| PY-180 | 通过 | PinyinSessionDemoteTest.aDemotedWordGoesPastTheFirstPageTillPicked 0.0 s；PinyinSessionDemoteTest.onlyTheFirstPageIsOfferedIt 0.0 s；DemoteUatTest.pinyinPutsAWordPastThePageTillPickedAndAPinWins 0.3 s |
| PY-181 | 通过 | CandidateLearningMenuTest.aDemotionIsWordedDoneWithItsUndoAndSaidInWhy 0.0 s；EnginesDemoteTest.aDemotionIsMadeFromTheMenuListedAndTakenOff 0.0 s；DemoteUatTest.pinyinPutsAWordPastThePageTillPickedAndAPinWins 0.3 s |
| PY-182 | 通过 | PinyinSessionGlideHabitTest.aGlideRanksByWhatTappingFullPinyinLearned 0.0 s；PinyinSessionGlideHabitTest.aGlidedWordIsDemotedTillPicked 0.0 s；DemoteUatTest.aGlideIsDemotedUnderItsFullPinyin 0.2 s |
| PY-183 | 通过 | CodeCorrectedUatTest.aCorrectedPieceIsGreyOnTheStripAndNotInTheField 0.8 s；PreeditCorrectedTest.aCorrectedPieceIsInTheHintColour 3.1 s；KeyRouterPreeditMarksTest.eachMarkedPlaceIsAPieceOfItsOwn 0.0 s；PinyinSessionPreeditMarksTest.aSlipInFullPinyinIsMarked 0.0 s；PinyinSessionPreeditMarksTest.aMisspellingIsMarkedAsTyped 0.0 s；PinyinSessionPreeditMarksTest.shuangpinsSlipAndUsTypoAreMarked 0.0 s |
| PY-186 | 通过 | FilterBarUatTest.whileOfferingWhatComesNextTheBarHasNoKey 0.1 s |
| PY-19 | 通过 | PinyinUatTest.eachSwitchTurnedOffTakesItsCandidates 1.2 s |
| PY-20 | 通过 | PinyinUatTest.fuzzyZZh 0.3 s |
| PY-21 | 通过 | PinyinUatTest.fuzzyOffByDefault 0.3 s |
| PY-22 | 通过 | PinyinUatTest.chineseAndEnglishMixed 0.5 s |
| PY-24 | 通过 | PinyinUatTest.uThenStrokes 0.2 s |
| PY-26 | 通过 | PinyinUatTest.wordsThatMayFollowAfterACommit 0.2 s |
| PY-27 | 通过 | PinyinUatTest.typingPutsTheWordsThatMayFollowAway 0.3 s |
| PY-29 | 通过 | CandidateMenuUatTest.blockingAWordSaysWhereAndAsksFirst 0.1 s |
| PY-302 | 通过 | StrokeUatTest.aSlowStartWhileTypingIsTheLongPressNotAStroke 0.0 s |
| PY-303 | 通过 | StrokeUatTest.theSensitivityIsReadAtEachTouch 0.1 s |
| PY-31 | 通过 | PinyinUatTest.pinnedFirstThenUnpinned 0.2 s |
| PY-310 | 通过 | PinyinSeparatorUatTest.aSeparatorShowsAtOnceAndOneIsEnough 0.3 s |
| PY-311 | 通过 | AsideNamesUatTest.aSymbolNameNotFirstStillBringsIt 0.5 s；AsideNamesUatTest.offNoSymbol 0.2 s |
| PY-313 | 通过 | PinyinSessionColumnLettersTest.theFourteenKeysUiOffersItsLetters 0.0 s |
| PY-32 | 通过 | PinyinUatTest.forgettingWhatWasLearned 0.4 s |
| PY-33 | 通过 | CandidateMenuUatTest.theMenuShowsTheRowsTheEngineGivesAndForgetOnceLearned 0.1 s；KeyboardHalvesUatTest.theMenuListsOnlyWhatApplies 0.2 s |
| PY-34 | 通过 | PinyinUatTest.aNamePickedPieceByPieceTwiceIsAWordAndInItsInitials 0.7 s |
| PY-340 | 通过 | FilterBarUatTest.theAuxCodeButtonIsShownAndLitAsTheEngineSaysAndATapIsTheHostsKey 0.0 s |
| PY-342 | 通过 | StrokeFilterUatTest.theFilterKeepsByTheOrderStrokeInputTypes 0.3 s；StrokeFilterUatTest.theFilterKeepsWhatStrokeInputListsAtEveryPrefixOfThe8105 0.4 s；StrokeFilterUatTest.aCharacterPastTheBmpIsKeptByItsStrokes 0.2 s |
| PY-37 | 通过 | PinyinUatTest.vulgarWordsAreNotOnTheFirstPage 0.2 s |
| PY-39 | 通过 | HostCasesUatTest.aLetterMissedIsTypedWhereTheRowIsTapped 0.3 s |
| PY-40 | 通过 | HostCasesUatTest.backspaceInTheMiddleOfThePinyin 0.3 s |
| PY-41 | 通过 | KeyboardUatTest.aSlowSpaceDragMovesThePinyinCursorAndTheRowFollowsIt 0.0 s；KeyboardUatTest.withoutTheVoicePackTheDefaultHoldLeavesTheSlowDragItsCursor 0.1 s |
| PY-42 | 通过 | HostCasesUatTest.aCharacterTakenHasNoCursorBeforeItAndBackspaceGivesItBack 0.1 s |
| PY-43 | 通过 | HostCasesUatTest.aStrokeMissedIsTypedWhereTheRowIsTapped 0.1 s |
| PY-44 | 通过 | PinyinUatTest.chaiziByTheParts 0.4 s |
| PY-45 | 通过 | PinyinUatTest.notPartsArePinyinAsEver 0.2 s |
| PY-46 | 通过 | AsideNamesUatTest.anEmojiNameNotFirstStillBringsIt 0.2 s；PinyinUatTest.anEmojiCandidateIsNotLearnedFirst 0.2 s |
| PY-48 | 通过 | PinyinUatTest.theDateTimeAndWeekdayBuiltIn 0.3 s |
| PY-49 | 通过 | PinyinUatTest.aBuiltInPhraseDeletedIsOneTurnedOffInTheCustomPhrases 0.2 s |
| PY-50 | 通过 | GlideUatTest.pinyinsGlideIsDrawnAsTheFingerGoes 0.0 s；GlideSessionTest.readingsAndLookupsAreTheSessionsShiftedPastTheOthers 0.0 s；PinyinUatTest.pinyinGlide 0.2 s |
| PY-52 | 通过 | PinyinUatTest.theBuiltInDatesTurnedOff 0.3 s |
| PY-54 | 通过 | PinyinUatTest.afterTheSameWordsPickedOnceIsSecondTwiceFirst 0.4 s |
| PY-64 | 通过 | HostReplayUatTest.aSentenceTypedBeforeIsNotToldAfterTheAppsOwnCommits 0.6 s |
| PY-68 | 通过 | CandidateMenuUatTest.aBlockIsTakenBackOnTheSpot 0.1 s |
| PY-69 | 通过 | CandidateMenuUatTest.whyItIsThereAndTheReportCopied 0.1 s |
| PY-72 | 通过 | WordsPagesUatTest.aPredictionTurnedOffListedUnderBlockedAndTakenBack 0.1 s；PinyinUatTest.aWordNoLongerOfferedAfterAnother 0.3 s |
| PY-73 | 通过 | PinyinUatTest.textAlreadyInTheFieldIsTheWordsBefore 0.3 s |
| PY-75 | 通过 | HostCasesUatTest.wordsSentFromAChatBoxAreLearnedWithNothingBefore 0.4 s |
| PY-77b | 通过 | PinyinUatTest.aWordGlidedTwiceGoesThirdUnderItsInitials 0.4 s |
| PY-84 | 通过 | GroupedKeyboardUatTest.theFourteenKeysAsIFlytekLaysThemOut 0.1 s |
| PY-85 | 通过 | Keys14UatTest.atTheKeysCentresTheFirstIsTheModelsAndYourIsOnThePage 0.3 s |
| PY-86 | 通过 | GroupedKeyboardUatTest.theCodeRowsSyllablesBesideTheCodeTheirWidthsAndTheirCap 0.1 s；KeyboardHalvesUatTest.aSyllablePickedLeadsTheCodeAndBackspaceGivesItBack 0.3 s |
| PY-87 | 通过 | GroupedKeyboardUatTest.theSeparatorWithNothingTypedIsPairedQuotes 0.1 s；Keys14UatTest.theSeparatorWithNothingTypedIsAQuoteAndWhileTypingSplitsXian 0.2 s |
| PY-88 | 通过 | GroupedKeyboardUatTest.aSwipeUpTypesTheCornerAndWhileTypingPicksThatCandidate 0.1 s；KeyboardHalvesUatTest.aCornersDigitTypesItselfOrPicksThatCandidateWhileTyping 0.2 s |
| PY-89 | 通过 | GroupedKeyboardUatTest.theLongPressIsTheGroupsLettersAroundTheCornerWithTheLettersSymbolsAbove 0.1 s；GroupedKeyboardUatTest.aLooseKeyAtTheLeftReachesItsFirstLetterAtTheEdge 0.1 s；KeyboardHalvesUatTest.aLetterOfTheLongPressWhileTypingFollowsTheFirstCandidate 0.2 s |
| PY-89b | 通过 | PopupKeyboardUiTest.atAnEdgeTheKeysOwnIsAtThatEndAndTheRestInward 0.0 s；GroupedKeyboardUatTest.theLongPressIsTheGroupsLettersAroundTheCornerWithTheLettersSymbolsAbove 0.1 s；PopupFocusTest.theKeysOwnComesFirstAndTheRestAsListed 0.0 s |
| PY-90 | 通过 | Keys14UatTest.theFourteenKeysLearnApartFromTheFullKeyboardAndYourWordsAreBoths 0.7 s |
| PY-91 | 通过 | GroupedKeyboardTest.theBottomRowHasNoChineseEnglishKeyAndTheLanguageSwitchFollowsItsSetting 0.1 s；GroupedKeyboardUatTest.theGlobeGoesToTheEnglishKeyboardAndBack 0.2 s；GroupedKeyboardUatTest.aPasswordOnTheFourteenKeysIsEnglishsFullKeyboard 0.1 s |
| PY-92 | 通过 | Keys14UatTest.keysWithNoReadingCommitAsTheirLetters 0.3 s |
| PY-93 | 通过 | GroupedKeyboardTest.theSpaceIsAtLeast15PercentOfTheRowInEveryField 0.0 s；GroupedKeyboardUatTest.anAddressFieldsDotComAndAtGoInAsTheyAre 0.1 s；KeyboardHalvesUatTest.inAnAddressFieldTheKeysGoInAsLettersBeforeDotComAndAt 0.4 s |
| PY-94 | 通过 | WordsPagesUatTest.aPinOnTheFourteenKeysSaysSoAndShowsItsLetters 0.0 s；WordsUatTest.aPinOnTheFourteenKeysIsListedUnderItsKeys 0.1 s |
| PY-95 | 通过 | Keys14UatTest.theBuiltInDatesUnderRqAndRiqi 0.4 s |
| PY-97 | 通过 | Keys14UatTest.syllablesTakenGoBackLastFirstAndATapInTheCodeOnlyMovesTheCursor 0.1 s |
| PY-98 | 通过 | GroupedKeyboardUatTest.theFourteenKeysDoNotGlide 0.1 s |
| QU-01 | 通过 | BarUatTest.holdingTheSymbolsKeyOpensQuickInput 0.1 s |
| QU-02 | 通过 | HostCasesUatTest.aMoodWordGivesKaomoji 0.1 s |
| QU-03 | 通过 | HostCasesUatTest.anEmojiByItsName 0.2 s |
| QU-04 | 通过 | HostCasesUatTest.aLatexNameGivesItsSymbol 0.1 s |
| QU-05 | 通过 | HostCasesUatTest.backspacingQuickInputEmptyLeavesIt 0.1 s |
| QU-06 | 通过 | HostCasesUatTest.unicodeByName 0.3 s |
| QU-07 | 通过 | HostCasesUatTest.unicodeByHexCode 0.2 s |
| QU-08 | 通过 | PinyinUatTest.quickInputOffersNoEnglishWords 0.2 s |
| QU-09 | 通过 | Keys14UatTest.unicodeOnTheFourteenKeysTakesTheCodeFromCornersAndHalves 0.3 s |
| QU-10 | 通过 | QuickPhraseBookTest.mineInOrderOfUseThenFileOrder 0.0 s；QuickPhraseMineTest.nothingTypedListsMineThenAddWithNothingLit 0.0 s |
| QU-11 | 通过 | QuickPhraseBookTest.findMatchesKeysStartCaseAsideMineFirst 0.0 s；QuickPhraseMineTest.theNineKeysFindAKeyByItsLettersShowingDigits 0.0 s；QuickPhraseMineTest.the14KeysFindByTheWholeKeyAndBackspaceKeepsStep 0.0 s |
| QU-12 | 通过 | KeyHandwritingUatTest.outOfQuickInputTheLettersAreWrittenOnAgain 0.0 s；QuickPhraseKeyboardUatTest.theZhuyinKeyboardsLendTheirPlaceToTheFullKeyboard 0.1 s；NineSceneGesturesTest.eachKeyIsWiredAsCommitted 0.0 s |
| QU-13 | 通过 | QuickPhraseMineTest.inAPasswordFieldMineCommitsButItsUseIsNotKept 0.0 s |
| QU-14 | 通过 | QuickPhraseMineTest.habitsOffShowNoneOfMine 0.0 s |
| QU-15 | 通过 | QuickPhraseSettingsUatTest.anEntryAddedChangedFoundAndDeleted 0.2 s；QuickPhraseSettingsUatTest.aKeyIsAsciiANoteAndAFolderAreSavedAndFolderChipsSortThePage 0.3 s；QuickPhraseSettingsUatTest.aBuiltInTableTurnedOffStaysOffAndTurnsOnAgain 0.1 s；QuickPhraseSettingsUatTest.theImportToastCountsEveryLineSkipped 0.0 s；QuickPhraseSettingsUatTest.aSwitchTurnedTwiceWhileTheFilesAreBusyNeverShowsTheFirstTurn 0.1 s；QuickPhraseManagerTest.putChangeAndRemoveRoundTripThroughTheFiles 0.0 s；QuickPhraseManagerTest.usedFromTheKeyboardReordersButAnEntryDeletedMeanwhileStaysGone 0.0 s；QuickPhraseManagerTest.importAddsNewOnesAndCountsTheSkipped 0.0 s；QuickPhraseManagerTest.builtInTablesTurnOffAndOn 0.0 s；QuickPhraseManagerTest.aDeletionUndoneIsPutBackWhereItWasWithItsTimeOfUse 0.0 s |
| QU-16 | 通过 | UserDataManagerTest.quickInputsEntriesOrderAndSwitchesRoundTripThroughABackup 0.3 s |
| QU-17 | 通过 | QuickPhraseKeyboardUatTest.aCandidatesCardCommitsCopiesEditsDeletesAndUndoes 0.2 s；QuickPhraseManagerTest.aDeletionUndoneIsPutBackWhereItWasWithItsTimeOfUse 0.0 s；QuickPhraseTest.aListMadeAgainKeepsItsPage 0.0 s；QuickPhraseTest.aListMadeAgainShorterKeepsTheLastPageAndLitIndexItStillHas 0.0 s；QuickPhraseMineTest.refreshedAfterAReloadTheListIsTheNewBooks 0.0 s |
| QU-18 | 通过 | QuickPhraseKeyboardUatTest.theClipboardSavesAnEntryAsQuickInputButNotAPasswordNorOneTooLong 0.3 s |
| QU-19 | 通过 | QuickPhraseSettingsUatTest.aContentTooLongIsToldAtOkAndNeverCut 0.1 s；QuickPhraseSettingsUatTest.theEditorAndWhatWasTypedOutliveTheActivityMadeAnew 0.2 s；QuickPhraseSettingsUatTest.theKeyboardAskingAgainOverAChangedEditorAsksFirst 0.2 s |
| QU-21 | 通过 | QuickPhraseSettingsUatTest.theKeyboardAskingAgainOverAChangedEditorAsksFirst 0.2 s；QuickPhraseSettingsUatTest.theKeyboardAskingBeforeARestoredEditorIsShownAsksOverItOnceItIs 0.3 s |
| QU-22 | 通过 | QuickPhraseTest.spaceWithNothingTypedCommitsTheEntryLitElseASpace 0.0 s |
| QU-23 | 通过 | HostCoreEnginesTest.quick input's own entry goes out as it is under traditional, a built-in one converted, neither learnt nor predicted from 0.0 s |
| QU-25 | 通过 | QuickPhraseSettingsUatTest.aKeyIsAsciiANoteAndAFolderAreSavedAndFolderChipsSortThePage 0.3 s；QuickPhraseFilesTest.aNotesTabsAndNoBreakSpacesAreSpacesSoItReadsBackAsItIsWritten 0.0 s；QuickPhraseMineTest.notesShowBesideTheContentAndAKeylessOneIsListedButNeverFound 0.0 s |
| QU-26 | 通过 | QuickPhraseSettingsUatTest.aKeyIsAsciiANoteAndAFolderAreSavedAndFolderChipsSortThePage 0.3 s；QuickPhraseSettingsUatTest.aFolderRenamedWhileShownStaysShown 0.2 s；QuickPhraseSettingsUatTest.aFolderNameTakenIsToldAndADeletionUndoneAndAKeyboardsEditKeepTheFolder 0.2 s；QuickPhraseManagerTest.foldersAreMadeRenamedAndDeletedWithNoEntryLostAndAMoveKeepsItsTime 0.4 s；QuickPhraseManagerTest.aDeletionUndoneAfterItsFolderWentPutsItBackIntoTheFolderMadeAgain 0.0 s；QuickPhraseFilesTest.version2RoundTripsNotesFoldersEmptyFoldersAndKeylessOnes 0.0 s；QuickPhraseFilesTest.version2ReadsCrLfLinesABomAndBarsOrFolderMarksInsideContent 0.0 s |
| QU-27 | 通过 | QuickPhraseSettingsUatTest.aFileOfBeforeIsConvertedAndItsKeylessOnesAreListedToBeGivenAKey 0.2 s；UserDataManagerTest.quickInputOfABackupOfBeforeIsReadConvertedAndOneOfNowKeepsItsFolders 0.3 s；QuickPhraseManagerTest.filesOfBeforeAreReadConvertedAndWrittenAnewAtTheNextChange 0.0 s；QuickPhraseManagerTest.anImportOfBeforeOrAComputersIsConvertedIntoItsFoldersKeylessOnesCounted 0.0 s；QuickPhraseFilesTest.aFileOfBeforeHasItsKeysSplitFromTheFirstCharacterNotAsciiOnAndNoneLost 0.0 s；QuickPhraseFilesTest.version2RoundTripsNotesFoldersEmptyFoldersAndKeylessOnes 0.0 s；QuickPhraseFilesTest.usedOfBeforeFindsTheEntriesItsKeysBecameAndVersion2KeepsNotesNotFolders 0.0 s；QuickPhraseFilesTest.anImportTakesKeylessOnesCountedTheirFoldersAndSkipsALongNote 0.0 s；QuickPhraseFilesTest.aFileOfNowABuildBeforeWroteAgainReadsAsItWasMeantNotWithBarsPiledUp 0.0 s；QuickPhraseFilesTest.aKeyThatWasABarAloneIsKeptAsItsNoteAndOneWithNeitherIsNoEntry 0.0 s；QuickPhraseFilesTest.anImportTakesANoteOfOtherSpacesAsItIsKept 0.0 s；QuickPhraseFilesTest.version2ReadsCrLfLinesABomAndBarsOrFolderMarksInsideContent 0.0 s；QuickPhraseFilesTest.version2KeepsTheContentLimitAndEachEntryOnce 0.0 s；QuickPhraseMineTest.notesShowBesideTheContentAndAKeylessOneIsListedButNeverFound 0.0 s |
| QU-28 | 通过 | QuickPhraseKeysTest.theNineKeysDigitIsItsLettersAndItself 0.0 s；EnginesImKeyboardsTest.theNewCodesStandForTheirInternalOnes 0.0 s |
| QU-31 | 通过 | QuickPhraseKeyboardUatTest.shownAsAListThePhrasesAreRowsInPlaceOfTheKeysATapCommits 0.1 s |
| QU-33 | 通过 | QuickPhraseKeyboardUatTest.fromTheNumberKeyboardQuickInputShowsTheLetters 0.3 s；QuickPhraseKeyboardUatTest.fromAPanelQuickInputShowsTheLetters 0.2 s；QuickPhraseKeyboardUatTest.fromTheNumberKeyboardTheListGoesBackToTheLetters 0.1 s |
| SET-02 | 通过 | SettingsMenuUatTest.enabledAndSelectedTheAppOpensOnItsHomePage 2.3 s |
| SET-03 | 通过 | SettingsPagesUatTest.theInputMethodsListed 0.0 s |
| SET-05 | 通过 | ImeSwitchUatTest.draggedFirstTheGlobeKeyGoesInTheNewOrder 0.1 s |
| SET-06 | 通过 | ImeSwitchUatTest.aDeletedInputMethodIsNoLongerGoneRoundTo 0.1 s |
| SET-08 | 通过 | ImeSwitchUatTest.theGlobeKeyGoesRoundAndTheSpaceSays 0.0 s |
| SET-12 | 通过 | SettingsPagesUatTest.addingAnInputMethodOffersNoNineKeysAndWubiFirst 0.1 s |
| SET-14 | 通过 | KotlinHostSchemeTest.anUpgradeKeepsItsScheme 0.1 s |
| SET-15 | 通过 | KotlinHostSchemeTest.aDroppedSchemeIsXiaoheAndTheUserIsToldOnce 0.2 s；KotlinHostSchemeTest.aZeroFourBackupRestoredHasItsSchemeRead 0.6 s |
| SET-26 | 通过 | ImeSwitchUatTest.afterAPauseTheGlobeKeyGoesBackToTheOneUsedBefore 0.1 s；ImeSwitchUatTest.aPasswordFieldsEnglishIsNotTheOneGoneBackTo 0.1 s |
| SET-27 | 通过 | ImeSwitchUatTest.theInputMethodsPageHasTheSwitchAndSaysWhatEachIs 0.1 s |
| SP-01 | 通过 | OtherInputMethodsUatTest.shuangpinZiranma 0.3 s |
| SP-02 | 通过 | ShuangpinUatTest.xiaohe 0.4 s |
| SP-03 | 通过 | GroupedKeyboardUatTest.microsoftsSemicolonKeyBesideL 0.1 s；HostCasesUatTest.microsoftsSemicolonIsAFinal 0.2 s |
| SP-04 | 通过 | ShuangpinUatTest.aSyllableWithNoInitial 0.3 s |
| SP-05 | 通过 | ShuangpinUatTest.twoKeysNoSyllableAreInitials 0.4 s |
| SP-07 | 通过 | ShuangpinUatTest.aWordMadeInFullPinyinTypesInShuangpinItsOrderItsOwn 0.6 s |
| SP-09 | 通过 | GlideUatTest.shuangpinWubiAndTheNineKeysGlidesAreDrawn 0.1 s；ShuangpinUatTest.everyKeyboardGlides 0.8 s |
| SP-100 | 通过 | PinyinSessionColumnLettersTest.shuangpinsNineKeysTakeLettersToo 0.0 s；ColumnLettersUatTest.shuangpinsNineKeysTakeLettersOneByOne 0.6 s |
| SP-13b | 通过 | ShuangpinUatTest.aWordTypedTwiceInFullGoesThirdUnderAPartWithinItsKeyboard 0.9 s |
| SP-13c | 通过 | ShuangpinUatTest.aWordTypedTwiceInFullGoesThirdUnderAPartWithinItsKeyboard 0.9 s |
| SP-14 | 通过 | ShuangpinKeysUatTest.theEighteenKeysAreThreeRowsOfCapitalsAndTheCodeRowOffersTheSyllables 0.1 s；ShuangpinUatTest.theEighteenKeysInXiaoheTypeASentenceAndOfferTheSyllables 0.3 s |
| SP-15 | 通过 | ShuangpinKeysUatTest.theNineKeysHaveThePhonesLettersAndTheColumnOffersTheSyllables 0.0 s；ShuangpinUatTest.theNineKeysInZiranmaTypeASentenceAndOfferTheSyllables 0.4 s |
| SP-16 | 通过 | ShuangpinKeysUatTest.theEighteenKeysHaveLAndSemicolonOnOneKeyAndNoSemicolonKey 0.0 s；ShuangpinUatTest.microsoftsIngIsTheLSemicolonKey 0.2 s |
| SP-17 | 通过 | ShuangpinUatTest.theEighteenKeysLearnApartFromTheFullKeyboard 0.3 s |
| SP-18 | 通过 | ShuangpinUatTest.enterOrASwitchCommitsTheReadingShownInLetters 0.5 s |
| SP-19 | 通过 | LearnedItemsFragmentTest.eachKeyboardsKindIsNamed 0.0 s；LearnedItemsFragmentTest.aGroupedKeyboardsKeysAreShownAsTheirLetters 0.0 s；WordsPagesUatTest.aPinOnTheEighteenKeysSaysSoWithItsSchemeAndLetters 0.0 s；WordsUatTest.pinsOnTheEighteenKeysAndTheFullListedUnderTheirKinds 0.3 s |
| SP-20 | 通过 | GroupedKeyboardTest.theBottomRowHasNoChineseEnglishKeyAndTheLanguageSwitchFollowsItsSetting 0.1 s；GroupedKeyboardUatTest.theGlobeGoesToTheEnglishKeyboardAndBack 0.2 s |
| SP-21 | 通过 | GroupedKeyboard18Test.theSpaceIsAtLeast15PercentOfTheRowInEveryField 0.1 s；GroupedKeyboardUatTest.theEighteenAndNineKeysInAnAddressField 0.2 s；KeyboardHalvesUatTest.inAnAddressFieldShuangpinsGroupedKeysGoInAsLettersOrTheWordTyped 1.5 s |
| SP-22 | 通过 | ShuangpinKeysUatTest.theNineKeysOneIsPunctuationWithNothingTypedTheSeparatorWhileTyping 0.0 s；ShuangpinUatTest.onTheNineKeysOneSeparatesTheSyllablesWhileTyping 0.5 s |
| SP-23 | 通过 | ShuangpinUatTest.microsoftsScreenSemicolonIsAMarkAndAnInitialTakenKeepsItsSyllables 0.7 s |
| SP-24 | 通过 | GroupedKeyboardUatTest.aNineKeyAtTheRightReachesItsLastLetterOnScreen 0.1 s；GroupedKeyboardUatTest.nineKeyShuangpinsLongPressesCodeRowAndTheNumbersStrip 0.2 s；KeyboardHalvesUatTest.aSyllableTakenOnTheNumbersPageGoesIntoTheCode 0.3 s |
| SP-25 | 通过 | StrokeFilterUatTest.shuangpinXiThenADownStroke 0.3 s；StrokeFilterUatTest.shuangpinXiOnTheGroupedKeysThenADownStroke 0.6 s |
| SP-26 | 通过 | InputMethodSettingsScreenTest.theFourteenKeysUnderMicrosoftShowAsTheEighteen 0.0 s；ImKeyboardsUatTest.shuangpinsFourteenKeysSendTheirOwnCodesAndAreNoneUnderMicrosoft 0.2 s |
| SP-27 | 通过 | KotlinHostSchemeTest.aNewInstallsShuangpinIsXiaohe 0.1 s；SettingsUatTest.theShuangpinSchemesAreTheKeptAndTheNew 0.0 s |
| SP-28 | 通过 | ShuangpinKeysUatTest.theEighteenKeysUnderASchemeWithoutTheSemicolonShowLAlone 0.0 s；ShuangpinKeysUatTest.theNineKeysUnderASchemeWithoutTheSemicolonShowJklAlone 0.1 s；GroupedKeyboard18Test.pinyinsEighteenKeysShowLWithoutTheSemicolon 0.0 s |
| SP-29 | 通过 | EnginesWordCardTest.theSameWordTypedAnyWayIsReadTheSame 0.0 s |
| SP-30 | 通过 | EnginesLearningTest.theMenuSaysAWordTypedIsReadByItsKeysAlone 0.0 s；PinyinSessionAbbrevTest.wordsTypedAllByInitialsGoSecondOnTheWayToAWordTypedInFull 0.0 s；PinyinSessionAbbrevTest.aWordTypedByInitialsStaysWhereItIsOnceAcceptedAndThePickTwiceTakesFirstBack 0.0 s；ShuangpinUatTest.aWordTypedWithItsFirstSyllableWholeAndTheRestByInitials 0.7 s |
| SP-31 | 通过 | ShuangpinUatTest.twoKeysThatMakeASyllableStayThatSyllableFirst 0.3 s；ShuangpinUatTest.wholeSyllablesReadAsBeforeTheAbbreviations 1818.0 s；ShuangpinUatTest.wholeSyllablesReadAsBeforeTheAbbreviationsInASessionThatLearns 127.6 s |
| SP-32 | 通过 | ShuangpinUatTest.aWordTypedByItsInitialsOnly 0.6 s |
| SP-33 | 通过 | PinyinSessionAbbrevTest.aWordTypedByInitialsStaysWhereItIsOnceAcceptedAndThePickTwiceTakesFirstBack 0.0 s；ShuangpinUatTest.aWordTypedPartlyByInitialsIsLearnedUnderThoseKeys 0.7 s |
| SP-34 | 通过 | PinyinSessionAbbrevTest.aWordPickedInFullGoesSecondUnderAPairItsInitialsSpell 0.0 s；ShuangpinUatTest.aWordUsedInFullGoesSecondUnderAPairItsInitialsSpell 0.4 s |
| SP-35 | 通过 | PinyinSessionAbbrevTest.aWordAddedByHandGoesSecondUnderAPairItsInitialsSpell 0.0 s；ShuangpinUatTest.aWordAddedByHandGoesSecondUnderAPairItsInitialsSpell 0.5 s |
| SP-36 | 通过 | ShuangpinUatTest.whatIsPinnedOrPickedUnderACodeReadWholeIsRankedThere 1.0 s |
| SP-37 | 通过 | StrokeFilterUatTest.keyiThenAHengPutsTwoCharactersAloneRightAfterTheFirst 1.8 s |
| SP-38 | 通过 | NeighbourSlipTest.aSlipCostsByHowFarTheTapIsFromTheKeyMeant 0.0 s；NeighbourSlipTest.shuangpinReadsTwoKeysWithOneSlippedWhereTapped 0.0 s；NeighbourSlipTest.eachShuangpinSchemeReadsTheKeyTappedTowards 0.0 s |
| SP-39 | 通过 | NeighbourSlipTest.aSlipCostsByHowFarTheTapIsFromTheKeyMeant 0.0 s；NeighbourSlipTest.eachShuangpinSchemeReadsTheKeyTappedTowards 0.0 s |
| SP-40 | 通过 | NeighbourSlipTest.aSlipCostsByHowFarTheTapIsFromTheKeyMeant 0.0 s；NeighbourSlipTest.eachShuangpinSchemeReadsTheKeyTappedTowards 0.0 s |
| SP-41 | 通过 | NeighbourSlipTest.consonantsAloneReadAsTypedWhereTappedInTheMiddle 0.0 s；PinyinSessionAbbrevSlipTest.aWordTypedIsReadByItsInitialsBeforeASlipOfThem 0.0 s；ShuangpinUatTest.initialsInTheMiddleReadTheWordsTypedWhereverTapped 0.0 s |
| SP-42 | 通过 | PinyinSessionSlipTest.shuangpinsCodeShowsTheSyllableAsMeant 0.0 s |
| SP-43 | 通过 | PinyinSessionAbbrevTest.aWordAddedByHandIsReadByAKeyAlone 0.0 s；ShuangpinUatTest.aWordAddedByHandIsReadByAKeyAloneAtOnce 0.4 s |
| SP-44 | 通过 | HabitCountsTest.theNodesToAWordTypedAreThoseOfEachReadingItWasTypedAt 0.0 s；PinyinSessionAbbrevTest.aWordNotTypedForThirtyTypingDaysIsReadByWholeSyllablesOnlyAgain 0.0 s；PinyinSessionAbbrevTest.aWordPinnedIsReadByAKeyAloneThoughNotTypedForThirtyTypingDays 0.0 s；PinyinSessionAbbrevTest.aWordPickedUnderAKeyReadAloneIsTypedThatDay 0.0 s |
| SP-45 | 通过 | PinyinDecoderTypedTest.aKeyReadAloneReadsOnlyTheWordsTypedOrChosen 0.0 s；PinyinDecoderTypedTest.aKeyReadAloneReadsNoMergedOrImportedWordNeverTyped 0.0 s |
| SP-46 | 通过 | PinyinSessionAbbrevGroupedTest.withNoHabitsAKeyIsNotReadAlone 0.0 s；PinyinSessionAbbrevTest.withNoHabitsAKeyIsNotReadAlone 0.0 s；ShuangpinUatTest.withTheHabitsOffNoKeyIsReadAlone 0.6 s；ShuangpinUatTest.theGroupedKeyboardsReadAWordTypedByItsInitials 2.4 s |
| SP-48 | 通过 | GroupedKeyboardTapTest.everyGroupedKeyboardsTapCarriesTheKeysAroundItAsTheEngineReadsThem 0.0 s；NeighbourTouchTest.aGroupKeysTapGoesWithTheGroupsAroundItAsTheEngineReadsThem 0.3 s；NeighbourSlipTest.shuangpinsEighteenAndFourteenKeysReadAGroupAsTheOneNextToIt 0.0 s；EnginesTest.shuangpinsEighteenKeysAndDachenReadASlipUnlessSlipsAreOff 0.0 s；PinyinSessionSlipTest.onShuangpinsEighteenKeysTheKeyMeantIsLearnedAsItsCode 0.0 s |
| SP-49 | 通过 | GroupedKeyboardTapTest.everyGroupedKeyboardsTapCarriesTheKeysAroundItAsTheEngineReadsThem 0.0 s；NeighbourTouchTest.aGroupKeysTapGoesWithTheGroupsAroundItAsTheEngineReadsThem 0.3 s；NeighbourSlipTest.shuangpinsEighteenAndFourteenKeysReadAGroupAsTheOneNextToIt 0.0 s |
| SP-50 | 通过 | NeighbourTouchTest.shuangpinsNineKeysDigitsGoWithTheirCodesAround 0.1 s；T9ShuangpinKeyboardTest.aDigitKeysTapGoesWithWhereItFellAndTheKeysAroundItByTheirCodes 0.1 s；NeighbourSlipTest.shuangpinsNineKeysReadADigitAsTheOneItWasTappedTowards 0.0 s |
| SP-51 | 通过 | GroupedKeyboardOwnGroupsTest.theEighteenKeysRearrangedAreDrawnAsWrittenAndTypedAsTheEighteenKeys 0.0 s；LayoutImportGroupedTest.theUatsGroupedLayoutsAreTheSeventeenKeysAndTheEighteenRearranged 0.0 s；KeyboardCustomTest.theBuiltInGroupsRearrangedAreTheBuiltInKeyboardOnEitherInputMethod 0.0 s；CustomGroupsUatTest.theEighteenKeysRearrangedTypeZiranmaAsTheEighteenKeys 0.5 s |
| SP-52 | 通过 | PinyinDecoderTypedTest.theGroupedKeyboardsReadOnlyTheWordsTypedByAKeyAlone 0.0 s；PinyinSessionAbbrevGroupedTest.aWordTypedIsReadByItsInitialsOnEveryKeyboard 0.0 s；ShuangpinUatTest.theGroupedKeyboardsReadAWordTypedByItsInitials 2.4 s |
| SP-53 | 通过 | PinyinDecoderTypedTest.theGroupedKeyboardsReadOnlyTheWordsTypedByAKeyAlone 0.0 s；PinyinSessionAbbrevGroupedTest.aWordTypedIsReadByItsInitialsOnEveryKeyboard 0.0 s；ShuangpinUatTest.theGroupedKeyboardsReadAWordTypedByItsInitials 2.4 s |
| SP-54 | 通过 | PinyinDecoderTypedTest.theGroupedKeyboardsReadOnlyTheWordsTypedByAKeyAlone 0.0 s；PinyinSessionAbbrevGroupedTest.aWordTypedIsReadByItsInitialsOnEveryKeyboard 0.0 s；ShuangpinUatTest.theGroupedKeyboardsReadAWordTypedByItsInitials 2.4 s；ShuangpinUatTest.theNineKeysPutAWordTypedSecondUnderACodeTheyReadWhole 0.4 s |
| SP-55 | 通过 | HabitRankerTest.wordsTypedReadAloneGoBeforeOrAfterTheFirstByHowTheCodeReads 0.0 s；PinyinSessionAbbrevTest.aWordPickedInFullGoesSecondUnderAPairItsInitialsSpell 0.0 s；ShuangpinUatTest.aWordUsedInFullGoesSecondUnderAPairItsInitialsSpell 0.4 s；ShuangpinUatTest.whatIsPinnedOrPickedUnderACodeReadWholeIsRankedThere 1.0 s |
| SP-56 | 通过 | PinyinSessionAbbrevTest.wordsTypedAllByInitialsGoSecondOnTheWayToAWordTypedInFull 0.0 s；PinyinSessionAbbrevTest.theGateIsOpenedByAWordTypedPastTheFirstWordsRead 0.0 s；ShuangpinUatTest.aWordTypedByInitialsGoesSecondOnTheWayToAWordTypedInFull 1.8 s |
| SP-57 | 通过 | PinyinDecoderTypedTest.wordsTypedReadAloneAreKeptPastTheCapButNotOnesSlipped 0.0 s；PinyinSessionAbbrevSlipTest.wordsTypedOrAddedAreRaisedByTheirInitialsBesideASlip 0.0 s |
| SP-58 | 通过 | PinyinSessionAbbrevGroupedTest.theNineKeysOneKeyReadsAsTheSeparator 0.0 s；ShuangpinUatTest.theGroupedKeyboardsReadAWordTypedByItsInitials 2.4 s；ShuangpinUatTest.microsoftsSemicolonAfterAKeyAloneReadsAsBefore 0.2 s |
| SP-59 | 通过 | PinyinSessionAbbrevTest.aWordPickedInFullGoesSecondUnderAPairItsInitialsSpell 0.0 s；ShuangpinUatTest.aWordUsedInFullGoesSecondUnderAPairItsInitialsSpell 0.4 s |
| SP-60 | 通过 | PinyinSessionKeysShownTest.eachKeyboardShowsTheSchemesKeysAndPinyinWithTheSwitchOff 0.0 s；PinyinSessionKeysShownTest.initialsAPickAndSeparatorsShowAsKeysToo 0.0 s；PinyinSessionKeysShownTest.theCursorIsAmongTheKeysShown 0.0 s；PinyinSessionKeysShownTest.theCursorNeverStopsInsideATakenSyllable 0.0 s；PinyinSessionKeysShownTest.backspaceLeavesTheRestAsKeys 0.0 s；PinyinSessionKeysShownTest.aUTypedAsUmlautShowsTheKeyPressed 0.0 s；PinyinSessionKeysShownTest.aGroupedKeyShowsTheLetterReadNotTheGroup 0.0 s；PinyinSessionKeysShownTest.aSlippedKeyShowsAsTheKeyMeant 0.0 s；PinyinSessionKeysShownTest.enterPutsInTheKeysShown 0.0 s；ShuangpinUatTest.theCodeShowsTheKeysPressedOnEveryKeyboardWhenSet 2.0 s |
| SP-61 | 通过 | ShuangpinUatTest.theCodeShowsTheKeysPressedOnEveryKeyboardWhenSet 2.0 s |
| SP-62 | 通过 | FuzzyUatTest.fuzzyPinyinReadsEverySchemeAsFullPinyinDoes 8.9 s |
| SP-63 | 通过 | FuzzyUatTest.aSyllableTakenOnTheGroupedKeysStillReadsTheFuzzyPairsOn 9.9 s |
| SP-64 | 通过 | FuzzyUatTest.anInitialTakenOnTheGroupedKeysReadsItsFuzzyPartner 1.9 s |
| SP-65 | 通过 | PinyinSessionKeysShownTest.theBarShowsTheKeysTheCodeShowsAndTakesAsBefore 0.0 s；ShuangpinUatTest.theBarShowsTheKeysAsTheCodeDoesWhenSet 1.9 s |
| SP-70 | 通过 | ShuangpinLatinUatTest.chineseAndEnglishMixedInEverySchemeOnEveryKeyboard 30.9 s |
| SP-71 | 通过 | ShuangpinLatinUatTest.chineseAndEnglishMixedInEverySchemeOnEveryKeyboard 30.9 s |
| SP-72 | 通过 | ShuangpinLatinUatTest.offReadsNoneAndOnLeavesChineseAlone 22.5 s |
| SP-73 | 通过 | ShuangpinLatinUatTest.theNineKeysOfferLatinWordsWhileTheSwitchIsOn 6.2 s |
| SP-74 | 通过 | ShuangpinSegmenterTest.shoudaosKeys 0.0 s |
| SP-75 | 通过 | ImKeyboardsTest.schemesTypingTheSemicolonOfferNoFourteenKeys 0.0 s；GroupedShuangpinSegmenterTest.everySyllableTypedInEverySchemeReadsBackOnBothKeyboards 0.0 s；PinyinSessionKeysShownTest.eachKeyboardShowsTheSchemesKeysAndPinyinWithTheSwitchOff 0.0 s |
| SP-76 | 通过 | PopupOverridesLayoutTabTest.luan17HasATabOfItsOwnKeysWhileShuangpinIsOnWithIt 0.1 s；ImKeyboardsTest.luan17IsTypedOnItsOwnKeyboardAloneAndLeavesTheChoiceAsItWas 0.0 s；LabelLinesTest.luan17sKeysShowOnlyTheirInitials 0.0 s；LabelLinesTest.aLabelsLinesGiveWayToTheKeysMarksAsOneLabel 0.0 s |
| SP-77 | 通过 | ShuangpinSegmenterTest.luan17sKeys 0.0 s |
| SP-78 | 通过 | InputMethodSettingsScreenTest.noKeyboardRowUnderLuan17AndTheChosenOneBackAfter 0.0 s；ImKeyboardsTest.luan17IsTypedOnItsOwnKeyboardAloneAndLeavesTheChoiceAsItWas 0.0 s |
| SP-79 | 通过 | ShuangpinSegmenterTest.aLetterAnotherInitialTookIsNoLongerItsOwn 0.0 s |
| SP-80 | 通过 | HostCoreShuangpinCapitalTest.theScreensShiftOrLongPressUStartsThem 0.0 s；EnginesShuangpinChaiziTest.aCapitalUReadsThePartsInTheSchemesKeysOrFullPinyin 0.0 s |
| SP-81 | 通过 | EnginesShuangpinCapitalLearnTest.aDictionaryWordAfterUIsLearnedWhatTheFallbackPutTogetherIsNot 0.0 s；EnginesShuangpinChaiziTest.aSpaceOrDigitRightAfterTheCapitalGoesInAfterIt 0.0 s；EnginesShuangpinChaiziTest.noPartsLeaveTheCapitalAndTheShuangpinAfterIt 0.0 s |
| SP-82 | 通过 | EnginesShuangpinChaiziTest.aCapitalUThenStrokesLooksUpByStrokes 0.0 s |
| SP-83 | 通过 | ShuangpinPartsTest.aCodeReadBothWaysPutsTheSchemesReadingFirst 0.0 s |
| SP-84 | 通过 | ShuangpinPartsTest.everyFullKeyboardSchemeReadsItsOwnKeysAndFullPinyin 0.0 s；EnginesShuangpinChaiziTest.everyFullKeyboardSchemeLuan17Too 0.0 s |
| SP-85 | 通过 | HostCoreShuangpinCapitalTest.underCapsLockUIsTheApps 0.0 s；EnginesShuangpinChaiziTest.capsLockOrTheSwitchOffLeaveTheCapitalToTheApp 0.0 s |
| SP-86 | 通过 | HostCoreShuangpinCapitalTest.hardwareShiftUStartsTheParts 0.0 s |
| SP-87 | 通过 | GroupedKeyboardTest.theKeyListsUIsChaiziOfTheKeyboardsSession 0.0 s；ChaiziAllKeyboardsUatTest.niuniuniuAndShuishuishuiOnEveryGroupedKeyboard 3.4 s |
| SP-88 | 通过 | ChaiziAllKeyboardsUatTest.niuniuniuAndShuishuishuiOnEveryGroupedKeyboard 3.4 s |
| SP-89 | 通过 | ShuangpinPartsTest.luan17sTwoInitialKeysOfferEachSpellingsCommonestBeforeAnyRarer 0.0 s；EnginesShuangpinChaiziTest.luan17sUReadsPartsButNoStrokes 0.0 s；ChaiziAllKeyboardsUatTest.luan17sDTypesUThenItsPartsKeys 0.2 s |
| SP-90 | 通过 | CandidatesReadOnUatTest.luan17sTapOnTheExpandedPanelPicksTheWordItShowed 0.5 s |
| SP-91 | 通过 | GridPickReadOnUatTest.aGridCellPutsInTheWordItShows 0.1 s；CandidatesReadOnUatTest.xiaohe18sPanelAndBarPastTheSixthPickTheWordShown 1.3 s |
| SP-92 | 通过 | InputMethodConfigFragmentTest.theShuangpinPageReadsInitialsAloneAgainOnComingBack 0.0 s；InputMethodSettingsScreenTest.unpairedSlipsTurnOnOnlyWithInitialsAloneOff 0.0 s；NeighbourSlipTest.unpairedKeysReadAMidKeySlipOnlyWithTheSwitchOnAndInitialsAloneOff 0.0 s；NeighbourSlipTest.unpairedGroupsReadAMidKeySlipToo 0.0 s；PinyinSessionPreeditMarksTest.shuangpinsSlipAndUsTypoAreMarked 0.0 s |
| SP-94 | 通过 | InputMethodSettingsScreenTest.aLayoutWaitingForAnotherSchemeIsNotListedUnderLuan17AndLuan17PickedKeepsIt 0.0 s；CustomKeyboardTest.underLuan17ALayoutWaitingForAnotherSchemeIsKeptWhenLuan17IsPicked 0.0 s |
| ST-01 | 通过 | SettingsUatTest.theHomePage 0.1 s |
| ST-02 | 通过 | SettingsMenuUatTest.searchingFindsFuzzyPinyinAndGoesThere 0.1 s |
| ST-03 | 通过 | SettingsMenuUatTest.helpOpensTheManual 0.0 s |
| ST-05 | 通过 | SettingsUatTest.aDarkThemeTurnsPreviewAndKeyboardDark 0.2 s |
| ST-10 | 通过 | SettingsEffectUatTest.keyboardHeightFollowsTheSetting 0.1 s；KeyboardSizesTest.turnedTheRowIsTheSameOnEveryScreenOfAKind 0.0 s |
| ST-100 | 通过 | PopupOverridesFragmentTest$Dialog.anotherKeyboardsLongPressIsSetByName 0.1 s；PopupOverridesFragmentTest$Dialog.aListBackToTheEditorsDefaultStoresNothing 0.6 s；PopupOverridesFragmentTest$Dialog.everyKeysEditorStartsFromItsKeyboardsOwnLongPress 5.0 s；PopupOverridesFragmentTest$Row.anEmptiedListIsOffItsRowGoneToo 0.1 s；SwipeSlotsUatTest.aGroupKeysLongPressSetByName 0.1 s |
| ST-106 | 通过 | PopupOverridesFragmentTest$Dialog.eachWaysNoteIsWhatTheKeyboardMakesOfIt 0.5 s |
| ST-107 | 通过 | SettingsUatTest.theNineKeysSettingsAreASectionOfEachKeyboardsPage 0.2 s |
| ST-108 | 通过 | KeyListsUpgradeTest.v052sLongPressesMoveOverAndTheOldOnesStay 0.0 s；KeyListsUpgradeTest.aBackupImportedIsMigratedAtTheStartAfterOr0_6sKept 0.3 s |
| ST-109 | 通过 | PopupOverridesFragmentTest$Dialog.numberPage 0.2 s |
| ST-11 | 通过 | SettingsEffectUatTest.sideAndBottomMarginsNarrowAndLiftTheKeys 0.1 s |
| ST-111 | 通过 | AppPrefsTest.theKeySoundVolumeIsASliderThatKeepsAnOlderLevel 0.0 s |
| ST-113 | 通过 | KeyShortcutsPageScreenshotTest.zhuyinNinesCapsAreOneHeightARow 0.1 s；ZhuyinShortcutsUatTest.zhuyinNinesCommaSaysItIsChangedOnTheFunctionKeysTab 0.1 s |
| ST-115 | 通过 | PackLayoutRefusedTest.aLayoutTheEngineRefusesDrawsTheAppsOwnOfItsId 0.0 s；PackLayoutRefusedTest.aLayoutRefusedIsNotMadeAgainAsWhatTheKeysShowChanges 0.0 s；PackLayoutRefusedTest.aRefusalInUseIsKeptThroughManyOthersAndLoggedOnce 1.9 s；PackLayoutRefusedTest.aLayoutRefusedInOneStateIsDrawnInAnotherAtTheSameSize 0.0 s；PackLayoutRefusedTest.theKeysTypedOnBeforeTheLayoutDrawnChangedSendTheDrawnLayoutsCodes 0.1 s；PackLayoutRefusedTest.aZhuyinKeyWhoseFaceChangedSendsTheSymbolItShows 0.1 s；PackLayoutRefusedTest.theAppsOwnLayoutDrawnInsteadIsTypedAsTheBuiltInGroups 0.0 s |
| ST-117 | 通过 | SettingsUatTest.theCodeRowsThreePlacesTheFieldOnlyOnceItsNoteIsAgreedTo 0.2 s |
| ST-118 | 通过 | FloatingCodeStripUatTest.theKeyboardIsAsHighOnEveryKeyboardAndLowerThanEmbedded 0.2 s；FloatingCodeStripUatTest.withTheCodeInTheFieldTheStripShowsTheSyllablesAlone 0.1 s |
| ST-119 | 通过 | DeveloperUatTest.voiceCorrectionsAskedAndRememberedAreCounted 0.1 s |
| ST-12 | 通过 | SettingsEffectUatTest.keyBorderSpacingAndCorners 0.1 s |
| ST-120 | 通过 | SwipeSlotsUatTest.aStrokeSlotSendsItsStroke 0.2 s；StrokeFilterUatTest.nineKeysWangThenAPieKeepsWhatTheMainlandStartsSo 0.1 s |
| ST-121 | 通过 | InputMethodSettingsScreenTest.thePauseOnTheSharedPageIsTheAppsPreference 0.0 s；InputMethodSettingsScreenTest.keyDrawingIsOneChoiceSummarizedByItself 0.0 s；HandwritingUatTest.aShortAndALongPause 0.3 s；SettingsUatTest.keyDrawingIsOneListOfItsChoices 0.1 s |
| ST-122 | 通过 | KotlinHostHandwritingTest.handwritingIsNoInputMethodToAdd 0.0 s |
| ST-123 | 通过 | PanelThemeTest.theInkOverTheLetters 0.0 s；HandwritingModeTest.theThemesInkOnlyWhereItStandsOutFromTheLetters 0.0 s |
| ST-124 | 通过 | InputMethodSettingsScreenTest.aSharedOptionSaysUnderItWhatItIsNoUseTo 0.0 s |
| ST-125 | 通过 | PopupMarksEditorTest.aFieldOfVariablesIsOneItemOfThemPreviewedAndTold 0.3 s；PopupMarksEditorTest.anItemOfVariablesIs64AtMostAndInsertedByName 1.9 s；PopupMarksEditorTest.aSwipesTextOfVariablesIsSetAndPreviewed 0.2 s |
| ST-127 | 通过 | PopupMarksEditorTest.noChinesePunctuationIsForTheMarksATableConverts 0.3 s；PopupMarksEditorTest.aKeyOfTheUsersOwnTableCanBeKeptAsIs 0.3 s；PopupMarksEditorTest.aDefaultListMarkedAloneIsStored 0.4 s |
| ST-128 | 通过 | BarIconsThemeTest.aThemesBarIconsAreDrawnTheOnesItDoesNotWriteTheApps 0.2 s；BarIconsThemeTest.aBuiltInThemeDrawsTheAppsAgain 0.1 s；BarIconsTest.everyToolbarButtonAndTheMenuKeyHaveANameAThemeMayWrite 0.0 s |
| ST-129 | 通过 | BarIconsThemeTest.aThemesUndoIsTheToolbarsAndTheShortcutsAlike 0.1 s；ScrollColumnIconTest.aCommandDrawsTheThemesIconElseTheApps 0.4 s；BarIconsTest.aNameIsOneThingDone 0.0 s |
| ST-13 | 通过 | SettingsEffectUatTest.swipeUpPositionNoneThenBottom 0.1 s |
| ST-130 | 通过 | BarIconsThemeTest.aThemeOfOneMenuStateDrawsThatOneTheOtherTheAppsTurnedNeitherTurned 0.2 s；BarIconsThemeTest.menuIconsNoneDrawnTurnTheAppsAsEver 0.4 s；BarIconsThemeTest.hideKeyboardsImagesAreEachPlacesOwnTillAThemeWritesIt 0.1 s |
| ST-131 | 通过 | EnginePaintTest.theBarsIconsAreThePages 0.0 s |
| ST-132 | 通过 | BarIconsThemeTest.theStatusPanelsCellsAndGearAreTheThemes 0.2 s；BarIconsThemeTest.thePanelsButtonsDoingACommandsJobAreTheThemes 0.2 s；BarIconsThemeTest.theButtonsBesideTheKeysAreTheThemes 0.2 s；BarIconsThemeTest.theFloatingCandidateWindowsKeyboardButtonIsTheThemes 0.1 s；BarIconsTest.theEnginesTogglesHaveANamePerState 0.0 s |
| ST-134 | 通过 | StrokeUatTest.theSensitivityIsReadAtEachTouch 0.1 s |
| ST-135 | 通过 | InputMethodSettingsScreenTest.theStrokeRowsAreThereWhileStrokesAreDrawn 0.0 s |
| ST-136 | 通过 | SettingsUatTest.everyInputMethodsPageAndTheSharedOnes 0.3 s；NeighbourSlipTest.theNineKeysReadADigitAsTheOneItWasTappedTowards 0.0 s |
| ST-137 | 通过 | SettingsUatTest.pinyinsKeyboardOnItsPageAndTheSharedOptionsSayingFourteenKeys 0.1 s |
| ST-14 | 通过 | SettingsEffectUatTest.noPopupOnKeyPress 0.0 s |
| ST-140 | 通过 | KeyboardStyleSettingsUatTest.theTwoStylesInPlaceOfTheThree 0.1 s；KeyboardStyleSettingsUatTest.notSetShowsTheTurnedScreensOwn 0.1 s；KeyboardStyleSettingsUatTest.aStyleChangedFromTheKeyboardShowsAtOnce 0.1 s |
| ST-143 | 通过 | ThemeSeparatorMigrationTest.thePacksInstalledAreGivenItOnceAndOnesImportedAfterAreNot 0.2 s |
| ST-145 | 通过 | HostConfigDirTest.anEditedPunctuationTableIsDeletedOnceOnTheUpgrade 0.0 s；HostConfigDirTest.withTheDataNotWritableThePunctuationResetWaits 0.0 s；HostConfigDirTest.aTableNotDeletedIsTriedAgainAtTheNextStart 0.0 s |
| ST-148 | 通过 | LayoutImportTest.theUatsLayoutsAreJudgedAsItSays 0.1 s |
| ST-149 | 通过 | LayoutImportTest.theUatsLayoutsAreJudgedAsItSays 0.1 s |
| ST-15 | 通过 | SettingsEffectUatTest.swipeUpThenDisabled 0.1 s；KeySwipeTest.bothOffLeavesTheKeyAsItWas 0.0 s |
| ST-151 | 通过 | PopupOverridesFragmentTest$Cards.theKeyboardsAreEightCardsToPickNotARowToSwipe 0.1 s；SettingsCardsLayoutTest.smallPhonesWindow 0.3 s |
| ST-152 | 通过 | PopupOverridesFragmentTest$Cards.aKeyboardsCardSaysHowManyOfItsKeysAreChanged 0.1 s；PopupOverridesFragmentTest$Cards.theFunctionKeysAreTwelveCellsFourAcross 0.1 s；PopupOverridesFragmentTest$Cards.undoIsTheTitleBarsAndResetAllInItsMenu 0.2 s |
| ST-153 | 通过 | PopupOverridesFragmentTest$Cards.theEditorsCardsOpenOneAtATimeEachSayingWhatIsSet 0.1 s；PopupOverridesFragmentTest$Row.aGroupOfNoFirstIsSaidToHaveNone 0.1 s；FoldCardTest.a card folded over its focused field lets the focus and the keyboard go 0.1 s；SettingsCardsLayoutTest.smallPhonesWindow 0.3 s |
| ST-154 | 通过 | PopupOverridesFragmentTest$Cards.theEditorsCardsOpenOneAtATimeEachSayingWhatIsSet 0.1 s；PopupOverridesFragmentTest$Cards.nothingMovesAsAnItemIsSelectedOrATextChosen 0.2 s |
| ST-155 | 通过 | PopupOverridesFragmentTest$Cards.multiSelectsStripsChooseAKeyboardsKeysAllOrNone 0.2 s |
| ST-156 | 通过 | SettingsIndexTest.strokeFilterFindsSixInEachLanguage 0.0 s；SettingsMenuUatTest.searchingAChoiceOpensItsSetting 0.2 s |
| ST-157 | 通过 | SettingsMenuUatTest.searchingAKeyCommandOpensTheKeysPageWithAHint 0.3 s |
| ST-158 | 通过 | SettingsMenuUatTest.searchingBySynonym 0.1 s |
| ST-159 | 通过 | SettingsIndexTest.strokeFilterFindsSixInEachLanguage 0.0 s；SettingsMenuUatTest.strokeFilterFindsTheSameSixInTraditionalChinese 0.1 s；SettingsMenuUatTest.strokeFilterFindsTheSameSixInEnglish 0.1 s |
| ST-16 | 通过 | SettingsEffectUatTest.aLongerLongPressDelay 0.0 s |
| ST-160 | 通过 | KeyStyleThemeTest.upAndDownVeryCompactIsDrawnTwoDpAndOneAtCompact 1.5 s；KeySpacingMigrationTest.theUpAndDownLevelsAreStoredByName 0.0 s |
| ST-165 | 通过 | SettingsMenuUatTest.searchingAKeyboardOrAButtonOfTheKeysPageGoesToIt 0.2 s |
| ST-166 | 通过 | RareCharsPageUatTest.searchingAGroupOpensThePageAtItsCard 0.2 s |
| ST-167 | 通过 | SettingsMenuUatTest.anActionOfThePagesMenuSaysWhereItIs 0.1 s |
| ST-168 | 通过 | SettingsPagesTest.everyTappableTextOnAHandPageIsSearched 1.3 s；SettingsMenuUatTest.aRowOfAPageDrawnByHandIsPointedAt 0.1 s |
| ST-169 | 通过 | SettingsMenuUatTest.aBuiltInThemeIsFoundByItsName 0.1 s |
| ST-17 | 通过 | SettingsEffectUatTest.holdingTheSpaceGoesToTheNextInputMethod 0.0 s；SpaceLongPressNextImTest.holdingTheSpaceWithOneInputMethodAsksToAddMore 0.8 s |
| ST-170 | 通过 | LayoutImportTest.theUatsPanelLayoutsAreTakenWithNoWarning 0.0 s |
| ST-172 | 通过 | LayoutImportTest.theUatsPanelLayoutsAreTakenWithNoWarning 0.0 s |
| ST-175 | 通过 | KotlinHostTest.theThemeLayoutsChosenAreToldOnce 0.0 s；ThemeLayoutsToListTest.atTheFirstStartThePacksBoardsAreListedAndThoseChosenSwitchedOnce 0.3 s；ThemeLayoutsToListTest.aPacksBoardLackingKeysIsListedAtTheFirstStartNotChosen 0.2 s；ThemeLayoutsToListTest.aStartThatEndedInTheMiddleIsTriedAgainThreeTimesAtMost 0.2 s；ThemeLayoutsToListTest.theStartListsOffTheMainThreadAndSwitchesOnItAfter 0.3 s；ThemeLayoutsToListTest.aStartKilledBetweenItsListingAndItsSwitchSwitchesAtTheNext 0.3 s |
| ST-176 | 通过 | ThemeLayoutsToListTest.bothSlotsPacksOfOneBoardTheShownOnesChosenTheOthersToldOf 0.2 s |
| ST-18 | 通过 | SettingsEffectUatTest.spaceSwipeOffLeavesTheCursor 0.0 s |
| ST-180 | 通过 | LayoutImportTest.theUatsSplitRowThatCannotBeHalvedIsTakenWithAWarning 0.0 s；ScaledRowsTest.aSplitRowThatCannotBeHalvedIsTold 0.1 s |
| ST-185 | 通过 | PopupOverridesLayoutTabTest.aLayoutInUseHasATabOfItsOwnKeys 0.1 s |
| ST-186 | 通过 | PopupOverridesLayoutTabTest.aLayoutNotInUseHasNoTab 0.1 s |
| ST-187 | 通过 | SwipeFatesTest.aLayoutOfTheUsersIsNamedByItsName 0.1 s |
| ST-188 | 通过 | LayoutImportTest.theUatsLayoutOfNamesIsTakenItsHeldKeyTold 0.0 s |
| ST-19 | 通过 | SettingsEffectUatTest.bracketsUnpairedWhenOff 0.1 s |
| ST-191 | 通过 | InputMethodSettingsScreenTest.aLayoutThatReadsButIsNotOfThisInputMethodIsSaidSo 0.0 s |
| ST-192 | 通过 | LayoutListFragmentTest.aCardBasedOnAnotherFamilysBoardIsPreviewedAsTheKeyboardDrawsIt 0.3 s；CustomKeyboardTest.oneBasedOnABoardOfAnotherFamilyFallsBackToItsOwnFamilys 0.0 s；LayoutCheckTest.aGroupedLayoutOnTheTwentySixKeysIsHeldToTheEighteenButToldOfItsOwnBase 0.0 s |
| ST-193 | 通过 | ThemeLayoutsToListTest.theSettingsOfARenamedKeyAreCopiedUnderItsNewName 0.3 s；RenamedKeysTest.aLongPressTurnedOffIsCopiedOff 0.0 s；RenamedKeysTest.swipesAreCopiedEachWayApart 0.0 s |
| ST-194 | 通过 | SettingsIndexTest.theTablesKeyboardIsFoundWhileALayoutOfTheUsersOnForThemHasItsKeys 0.0 s |
| ST-196 | 通过 | DeveloperUatTest.clearingTheClipboardDatabaseTakesTheFavouritesToo 0.1 s |
| ST-197 | 通过 | LayoutImportTest.theUatsLayoutsLackingKeysAreTakenAndTold 0.0 s；LayoutLacksTest.theNineKeysWithNoZeroAreTakenWithOneWarning 0.0 s；LayoutLacksTest.whatABoardLacksIsToldOnceAndTaken 0.2 s |
| ST-198 | 通过 | SettingsUatTest.pinyinsKeyboardOnItsPageAndTheSharedOptionsSayingFourteenKeys 0.1 s |
| ST-199 | 通过 | DeviceSummaryTest.theAboutPageSaysTheLevelTheCoresAndTheKernel 0.0 s |
| ST-20 | 通过 | SettingsEffectUatTest.noLanguageKeyAWiderSpace 0.1 s |
| ST-200 | 通过 | SkinImportUatTest.baiduTextSizeWeightMarkAndPressedIconColorComeOver 0.4 s |
| ST-201 | 通过 | SkinImportUatTest.rasterIconsAndThePressedIconAreTheSkins 0.2 s |
| ST-202 | 通过 | SkinImportUatTest.toolbarIconsThatMatchComeOverAndTheRestAreCounted 0.2 s |
| ST-203 | 通过 | SkinImportUatTest.anEncryptedSogouSkinImportsLikeItsPlainCopy 0.2 s |
| ST-204 | 通过 | SkinImportUatTest.aSogouSkinsFontDrawsTheLettersAndIsExported 0.1 s |
| ST-205 | 通过 | SkinImportUatTest.skinLayoutsAreOfferedUncheckedAndLeftOut 0.2 s |
| ST-206 | 通过 | SkinImportUatTest.checkedSkinLayoutsAreListedAndKeepTheAppsKeys 0.3 s |
| ST-207 | 通过 | SkinImportUatTest.aBdaSkinImportsWithItsNineSliceFaces 0.2 s |
| ST-208 | 通过 | SkinImportUatTest.aTrimeThemeOfIncludesAndPatchesImports 0.1 s |
| ST-209 | 通过 | SkinImportUatTest.theDarkPictureIsDrawnInDarkModeAndExported 0.3 s |
| ST-21 | 通过 | SettingsEffectUatTest.aCharacterMadeFirstIsTheCornerAndTheSwipe 0.1 s |
| ST-210 | 通过 | SkinImportUatTest.letterStickersReplaceTheLettersOnTwentySixKeysOnly 0.2 s |
| ST-211 | 通过 | SkinImportUatTest.anIflytekSkinImportsWithItsFacesAndColors 0.1 s |
| ST-213 | 通过 | SkinImportUatTest.plainConversionsKeepMinApp060AndNewOnesWrite063 0.4 s |
| ST-214 | 通过 | SkinImportUatTest.unsupportedSkinsSayWhichAndAreNotImported 0.1 s |
| ST-216 | 通过 | ThemeRasterIconTest.aPngWithAnAcTLChunkStillReadsDrawnByItsFirstFrame 0.0 s |
| ST-217 | 通过 | SkinThemeFeaturesTest.everyIconAndStickerFitsThePackWithOrWithoutKeyFaces 0.2 s；SkinThemeFeaturesTest.whatThePackHasNoRoomForIsLeftOutInItsOrderAndToldOf 0.0 s |
| ST-218 | 通过 | PopupOverridesFragmentTest$ScrollLists.theScrollListsAreACardBeforeTheFunctionKeysARowEach 0.1 s；PopupOverridesFragmentTest$ScrollLists.onlyTheNineKeysListsOfferNotConvertingAndNoneLeftCannotBeKept 0.1 s；PopupOverridesFragmentTest$ScrollLists.aLongPressEditorsItemsAreNotHeld 0.1 s；PopupOverridesFragmentTest$ScrollLists.aListIsPutBackAloneOrWithEverythingByResetAll 0.1 s |
| ST-219 | 通过 | PopupOverridesFragmentTest$ScrollLists.aListsItemsAreAddedDeletedAndACommandAdded 0.1 s |
| ST-22 | 通过 | PopupOverridesFragmentTest$Dialog.aKeyCodeAloneIsRefusedAndTheDialogStays 0.1 s；KeyCapsTest.theEnginesCapFadesItsWordsAloneAndOutlinesItsFace 0.0 s；SettingsEffectUatTest.charactersAddedThenTheDefaultBack 0.1 s；KotlinHostKeyboardTest.aCircledLetterLongPressedOnTheFourteenKeysIsTypedAsText 0.1 s；KotlinHostKeyboardTest.aParenthesisedDigitLongPressedOnShuangpinsNineKeysIsTypedAsText 0.2 s |
| ST-220 | 通过 | ScrollColumnMenuTest.aPhoneFieldsColumnOnTheNineKeysIsTheNineKeysOwn 0.1 s |
| ST-221 | 通过 | CustomKeyboardTest.aLetterLayoutsHorizontalColumnShowsTheFieldsListAndTypesIt 0.2 s；CustomKeyboardTest.aTouchInTheColumnIsItsAloneAndTheSpaceStillMovesTheCursor 0.2 s |
| ST-222 | 通过 | BackupUatTest.aBackupBringsTheScrollListsChanged 0.4 s |
| ST-225 | 通过 | LayoutImportTest.theUatsNumberBoardWithANineColumnIsToldItsFullPadLacksTheMinus 0.0 s |
| ST-226 | 通过 | AppPrefsTest.theLayoutsOfferedAreEachInputMethodsCurrentOneTillAnyIsStored 0.0 s；OfferedLayoutsTest.anUpgradeKeepsEachInputMethodsCurrentOneAlone 0.0 s |
| ST-227 | 通过 | LayoutListFragmentTest.useForTurnsOnWhatIsTickedAndOffWhatIsNot 0.1 s；ThemeImportLayoutsTest.aPacksLayoutsTakenAreOnForNoInputMethod 0.4 s；OfferedLayoutsTest.useForTicksAndAnImportsQuestion 0.0 s |
| ST-228 | 通过 | LayoutListFragmentTest.importedAgain 0.3 s；OfferedLayoutsTest.useForTicksAndAnImportsQuestion 0.0 s |
| ST-229 | 通过 | AppPrefsTest.theLayoutsOfferedAreEachInputMethodsCurrentOneTillAnyIsStored 0.0 s |
| ST-237 | 通过 | PopupOverridesFragmentTest$Cards.aCommandsWayCanBeDrawnAsTextOnlyACommands 0.2 s；PopupOverridesFragmentTest$Cards.aCommandWithNoNameCannotBeDrawnAsText 0.1 s |
| ST-238 | 通过 | SwipeSlotsTest.theMarkAndTheLabelGoWithTheirCommandWhenFlipped 0.0 s |
| ST-239 | 通过 | SwipeSlotsTest.aCommandDrawnAsTextIsStoredOnALineOfItsOwn 0.0 s |
| ST-242 | 通过 | SettingsUatTest.latinWordsTurnedOffOnThePinyinPageBeforeStayOffOnTheSharedPage 0.0 s |
| ST-243 | 通过 | PopupOverridesFragmentTest$Cards.aCommandDrawnAsTextTakesTheUsersOwnLabel 0.4 s；PopupOverridesFragmentTest$Cards.aLabelOnACommandThisLanguageDoesNotNameIsGreyedAndKept 0.2 s |
| ST-244 | 通过 | SwipeSlotsTest.theMarkAndTheLabelGoWithTheirCommandWhenFlipped 0.0 s；SwipeSlotsTest.aLabelIsALineOfItsOwnThatOlderBuildsSkip 0.0 s |
| ST-245 | 通过 | PopupOverridesFragmentTest$Cards.aTextsAliasStaysWithTheTextAlone 0.3 s |
| ST-25 | 通过 | AppLanguageUatTest.englishPickedTheKeyboardsOwnWordsAreEnglish 0.1 s；SettingsMenuUatTest.theLanguagesOfferedAreFour 0.1 s |
| ST-253 | 通过 | InputMethodSettingsTest.chaiziIsOneSharedSwitchNoUseToZhuyinAlone 0.0 s |
| ST-254 | 通过 | SettingsUatTest.chaiziTurnedOffOnThePinyinPageBeforeStaysOffOnTheSharedPage 0.1 s |
| ST-260 | 通过 | ZhuyinGroupsTest.eachClassOfTheFullBoardIsItsGroupAlone 0.0 s；ZhuyinGroupsTest.theNineKeysTonesAreAClassTheirMixedGroupsNone 0.0 s |
| ST-261 | 通过 | WindowThemeTest.overAPictureTheKeysFillGoesOnUnderTheBar 0.2 s；WindowThemeTest.overAPictureSeenThroughTheBarFollowsItsBottomRow 0.1 s；NavbarTintTest.theSystemPaintsTheBarOnOneUi7OrWhereTheKeysHaveNoRoomUnderThem 0.0 s；NavbarTintTest.theThemesOwnColourWinsThenWhatTheKeysEndOn 0.0 s；NavbarTintTest.underTheKeysTheirFillIsLaidWhereTheBaseDoesNotShowIt 0.0 s |
| ST-28 | 通过 | SettingsUatTest.everyInputMethodsPageAndTheSharedOnes 0.3 s |
| ST-29 | 通过 | DeveloperUatTest.theLiveLogOpensAndTheInspectorSwitchesOn 0.1 s；DeveloperUatTest.theInspectorInTheStatusAreaListsTheFieldsInputType 0.1 s |
| ST-31 | 通过 | SettingsMenuUatTest.aboutListsVersionsSourceAndLicenses 0.1 s |
| ST-32 | 通过 | SettingsUatTest.anInputMethodsPageAndTheHardwareKeyboardsSavedLeaveTheSharedOptions 0.1 s；PinyinUatTest.fuzzyZZh 0.3 s |
| ST-33 | 通过 | SettingsUatTest.theHomePage 0.1 s；SettingsUatTest.pagesFromTopToBottom 0.1 s；SettingsUatTest.everyInputMethodsPageAndTheSharedOnes 0.3 s |
| ST-34 | 通过 | TablesUatTest.predictionOffHoldsForTablesToo 0.1 s |
| ST-35 | 通过 | SettingsMenuUatTest.themesAreImportedAndOnesOwnExportedOrDeletedFromALongPress 0.2 s；MonetKeyStyleTest.itLastsARestart 0.0 s；MonetKeyStyleTest.itLastsASwitchToAnotherThemeAndBack 0.0 s；MonetKeyStyleTest.itsExportHasItWithItsColoursAsTheyAre 0.1 s |
| ST-350 | 通过 | CustomKeyboardTest.aZhuyinLayoutIsDrawnOnTheZhuyinKeyboards 0.1 s；ImKeyboardsTest.aZhuyinLayoutOfOnesOwnIsPinyinsTypedInZhuyin 0.0 s；ZhuyinLayoutCheckTest.aZhuyinBoardIsTypedByPinyinAndLacksItsSymbols 0.0 s |
| ST-352 | 通过 | InputMethodSettingsScreenTest.theStrokeRowsAreThereWhileStrokesAreDrawn 0.0 s |
| ST-353 | 通过 | InputMethodSettingsTest.theSharedOptionsAreOnTheSharedPageAlone 0.0 s |
| ST-354 | 通过 | PopupOverridesFragmentTest$Sides.aCharacterKeysRightSwipeIsACardWhileOn 0.1 s；PopupOverridesFragmentTest$Sides.underGlideTheSidesCardsSayWhyTheyAreOff 0.1 s；PopupOverridesFragmentTest$Sides.settingAllEmptyTakesTheSidesToo 0.1 s；KeyCapsTest.aCapDrawsItsRightSwipeAtItsPlaceWhileOn 0.1 s |
| ST-355 | 通过 | BackupUatTest.aBackupBringsTheFourWaysAnOlderOneLeavesTheSidesOff 0.7 s |
| ST-36 | 通过 | SettingsMenuUatTest.followingTheSystemAThemeTappedTakesBothSlots 0.2 s |
| ST-360 | 通过 | InputMethodSettingsScreenTest.aLuan17LayoutIsChosenUnderLuan17 0.0 s；InputMethodSettingsScreenTest.luan17PickedOverTheAppsKeyboardKeepsIt 0.0 s；CustomKeyboardTest.aLuan17LayoutIsDrawnOnLuan17sBoard 0.0 s；ImKeyboardsTest.aLuan17LayoutIsShuangpinsUnderLuan17AloneAndWaitsUnderAnother 0.0 s；Luan17LayoutCheckTest.aLuan17BoardIsTypedByShuangpinAndLacksItsKeys 0.0 s |
| ST-371 | 通过 | PortableRestoreTest.theAuxCodeTableGoesOnceAsItsOwnItemAndABackupWithoutOneLeavesThePhones 1.9 s；PortableRestoreTest.undoingARestoredAuxCodeTableOntoAPhoneWithoutOneDeletesIt 1.1 s |
| ST-372 | 通过 | DictionaryIntentFilterTest.aNamelessContentUriOfNoKnownTypeIsOpenedToo 0.0 s；OpenedFilesUatTest.aPackOpenedFromAFileManagerIsAskedAboutAndImportedOnThePacksPage 0.2 s；OpenedFilesUatTest.aBackupOpenedFromAFileManagerOpensTheBackupPageWithIt 0.4 s；OpenedFilesUatTest.aBackupOpenedWhileARestoreIsPendingOnlyOpensTheBackupPage 0.1 s；OpenedFilesUatTest.aWordListOpenedIsStillAskedAboutAsADictionary 2.5 s；OpenedFilesUatTest.aFileOfNoImportsNameIsSaidNotToBeImportable 0.1 s；OpenedFileTest.aFileIsToldByItsFirstEntryThenItsName 0.0 s |
| ST-40 | 通过 | KeyboardChoiceUatTest.theFourteenKeysChosenAreThereAtTheNextFocus 0.0 s；SettingsUatTest.pinyinsKeyboardOnItsPageAndTheSharedOptionsSayingFourteenKeys 0.1 s |
| ST-41 | 通过 | GroupedKeyboardUatTest.theCodeRowIsTallOnlyInPinyinOnTheFourteenKeys 0.2 s |
| ST-42 | 通过 | KeyboardChoiceUatTest.shuangpinsEighteenThenNineKeysChosenAreThereAtTheNextFocus 0.0 s；SettingsUatTest.shuangpinsKeyboardUnderItsScheme 0.1 s |
| ST-43 | 通过 | AppPrefsTest.theTwoSwitchesMoveOverToKeyDrawing 0.0 s |
| ST-44 | 通过 | AddressSettingsUatTest.theAddressPageItsListsAndRememberedAddresses 1.3 s |
| ST-45 | 通过 | SettingsUatTest.theNineKeysSettingsAreASectionOfEachKeyboardsPage 0.2 s |
| ST-46 | 通过 | SettingsUatTest.keyDrawingIsOneListOfItsChoices 0.1 s |
| ST-47 | 通过 | SettingsMenuUatTest.searchingFindsTheNineKeysAndTheAddressRows 0.1 s |
| ST-48 | 通过 | FloatingCodeStripUatTest.theStripComesWithTheFirstKeyAndGoesWithTheCode 0.0 s；FloatingCodeStripUatTest.aTapOnTheStripPutsTheCursorInTheCode 0.1 s；FloatingCodeStripUatTest.dockedTheStripTakesTouchesAndTheAppTheRest 0.1 s；FloatingCodeStripUatTest.theStripOnEachKeyboardLightAndDark 0.4 s；FloatingCodeStripUatTest.onTheTransparentThemesTheStripIsTheBarAsItLooks 0.2 s；FloatingCodeStripUatTest.aLongCodeScrollsInTheStripToTheCursor 0.0 s；FloatingCodeStripUatTest.theSwitchFlippedWithTheKeyboardUp 0.1 s；FloatingCodeStripUatTest.aSteadyNoticeMakesWayForTheStrip 0.1 s |
| ST-49 | 通过 | FloatingCodeStripUatTest.theKeyboardIsAsHighOnEveryKeyboardAndLowerThanEmbedded 0.2 s；FloatingCodeStripUatTest.theSyllablesAreInTheStripBesideTheCode 0.1 s |
| ST-50 | 通过 | FloatingCodeStripUatTest.oneHandedTheStripIsAtTheBoardsLeft 0.1 s；FloatingCodeStripUatTest.floatingTheStripIsOutsideTheKeyboardAndUnderItAtTheTop 0.1 s；FloatingCodeStripUatTest.inLandscapeTheStripIsOverTheKeyboard 0.1 s |
| ST-51 | 通过 | KeyCapsTest.atBottomTheSymbolIsUnderTheLetterButInItsCornerWhenCompact 0.0 s；CompactKeyboardUatTest.compactTextIsSmallerAndTheSymbolInItsCornerEvenAtBottom 0.1 s；CompactKeyboardUatTest.aBottomShortcutInTheFirstCornerFree 0.1 s；CompactKeyboardUatTest.theShortcutIsDrawnTopLeftBesideTheSymbol 0.1 s；CompactKeyboardUatTest.theKeysAreMadeAnewOnlyIntoOrOutOfCompact 0.1 s；CompactKeyboardUatTest.floatingTakesTheSmallerOfItsScaleAndCompacts 0.1 s；CompactKeyboardUatTest.oneHandedLettersStayInTheirRows 0.2 s；CompactKeyboardUatTest.turnedItIsCompactToo 0.1 s；CompactKeyboardUatTest.thePreviewIsCompactAsTheLevelIsPicked 0.3 s；CompactKeyboardScreenshotTest.everyKeyboardUpright 0.5 s；CompactKeyboardScreenshotTest.everyKeyboardTurned 0.8 s；CompactKeyboardScreenshotTest.floatingOneHandedAndDark 0.2 s；CompactKeyboardScreenshotTest.splitTurned 0.1 s；CompactKeyboardScreenshotTest.zhuyinOnASmallPhoneUpright 0.1 s；CompactKeyboardScreenshotTest.zhuyinOnASmallPhoneTurned 0.3 s |
| ST-52 | 通过 | ThemeLookScreenshotTest.everyThemeOnEveryKeyboard 1.4 s；ThemeLookScreenshotTest.oneHandedAndFloatingShowTheirOwnPartOfThePicture 0.4 s；ThemeLookScreenshotTest.splitTurned 0.4 s |
| ST-54 | 通过 | ThemeFilesManagerTest.aThemeWithAFileMissingIsRefusedAndNotListed 0.0 s；ThemeFilesManagerTest.aThemeOfALaterFormatIsSkippedAndLeftAsItIs 0.0 s；ThemeFilesManagerTest.whatThisAppAndOneBefore30ExportedIsImported 0.0 s |
| ST-55 | 通过 | ThemeFilesManagerTest.aThemeWhosePictureOrFontIsGoneIsNotListedAndTheUserIsToldItIsGone 0.0 s |
| ST-58 | 通过 | KeyStyleThemeTest.aChoiceIsOverTheThemeAndFollowingIsTheThemesOwn 0.0 s；KeyStyleThemeTest.changingOneTellsTheKeyboardOnce 0.0 s；KeyStyleThemeTest.theKeyboardDrawnIsSquareWhenChosen 0.2 s |
| ST-60 | 通过 | PacksUatTest.withoutTheTextPackTheKeyboardAsksForItAndATapOpensThePage 0.1 s |
| ST-61 | 通过 | PacksUatTest.aTextPackTooOldSaysWhichVersionIsNeeded 0.1 s |
| ST-62 | 通过 | PacksUatTest.thePageListsEachPacksStateAndWhatItIsFor 0.5 s |
| ST-63 | 通过 | PacksUatTest.eachFilesOutcomeIsToldAndTheUserMayDeleteTheirFiles 0.2 s |
| ST-65 | 通过 | PacksUatTest.aPackDamagedSinceItsImportIsSaidSoAndImportedAgainMended 0.2 s；PacksUatTest.aPackFoundDamagedIsStillSoAfterARestartTillImportedAgain 0.2 s |
| ST-72 | 通过 | ThemePackDialogsTest.whatIsUnderALongTextIsReachedOnALowScreen 0.0 s；ThemeLayoutsToListTest.anImportListsAloneOnceAndOneImportedAgainUpdatesTheSameLayout 0.1 s；ThemeLayoutsToListTest.aListFullTakesNoNewOneThePackRecordedAllTheSame 0.5 s；ThemeLayoutsToListTest.aPackImportedAgainReplacesOnlyTheLayoutItMadeAsItIs 0.3 s；ThemeLayoutsToListTest.onePackImportedUntickedIsRecordedNotListed 0.1 s；ThemePackLayoutsTest.theImportTellsTheLayoutsItWouldList 0.3 s |
| ST-82 | 通过 | PackStoreChangedTest.aTestBuildsVoicePackV3StaysInUseTillTheReleasedV2ReplacesIt 0.1 s |
| ST-84 | 通过 | ThemeNameClashTest.aThemeNamedAsABuiltInPackClashesAsABuiltInThemeDoes 0.0 s |
| ST-95 | 通过 | KeySpacingMigrationTest.eachLevelOfTheOneIsTheSameLevelOfBoth 0.0 s |
| ST-97 | 通过 | PopupOverridesFragmentTest$Dialog.aLettersSlotsAreSetInItsDialog 0.1 s；PopupOverridesFragmentTest$Dialog.aFocusedTextFieldKeepsTheChosenCommandUntilTypedIn 0.2 s；PopupOverridesFragmentTest$Dialog.theStepBackOutlivesThePage 0.1 s；TextVariableHelpTest.anotherWayPickedPutsTheTextsKeyboardAway 0.0 s；SwipeSlotsUatTest.aTextSlotShowsTwoCharactersAndTypesAll 0.0 s |
| ST-98 | 通过 | PopupOverridesFragmentTest$Dialog.flippingAllSwapsTheWaysAndTheirPlaces 0.3 s；PopupOverridesFragmentTest$Dialog.aPresetResetsEveryKeyAndCanBeTakenBack 0.1 s；PopupOverridesFragmentTest$Dialog.theSnackbarsStepBackWorksAfterThePageIsLeft 0.1 s；SwipeSlotsUatTest.flippedTheSwipesSwapAndTheMarksStay 0.0 s |
| ST-99 | 通过 | PopupOverridesFragmentTest$Dialog.selectedKeysAreSetAtOnce 0.5 s |
| T9-01 | 通过 | T9KeyboardScreenshotTest.theNineKeysLight 0.1 s；T9KeyboardScreenshotTest.theNineKeysDark 0.1 s |
| T9-02 | 通过 | OtherInputMethodsUatTest.nineKeysDigitsGiveASentence 0.1 s |
| T9-03 | 通过 | OtherInputMethodsUatTest.nineKeysTheSyllableColumnSettlesASyllable 0.1 s |
| T9-04 | 通过 | NineKeysUatTest.backspaceAfterASyllableGivesTheDigitsBack 0.1 s |
| T9-05 | 通过 | NineKeysUatTest.oneSeparatesSyllables 0.3 s |
| T9-09 | 通过 | T9UatTest.aLongPressedLetterGoesInAsItIs 0.0 s |
| T9-10 | 通过 | T9UatTest.aDigitKeySwipedUpTypesItsDigit 0.0 s |
| T9-101 | 通过 | StrokeUatTest.aFastTapOnTheNineKeysDriftingTowardTheNextKeyIsStillATap 0.1 s；StrokeUatTest.onLowAQuickStrokePastItsLiftIsReadAtOnce 0.0 s；StrokeUatTest.aHeldStrokeIsSentByItsTimerAndDroppedWhenTheFieldEnds 0.0 s |
| T9-102 | 通过 | ScrollColumnRestTest.stoppedBetweenTwoItemsItComesToRestOnTheNearest 0.0 s |
| T9-103 | 通过 | T9UatTest.startOverOnAnEmptyFieldTypesNothing 0.1 s |
| T9-11 | 通过 | T9UatTest.startOverClearsWhatIsTyped 0.0 s |
| T9-110 | 通过 | NineKeysUatTest.oneShowsItsSeparatorAtOnce 0.2 s |
| T9-112 | 通过 | PinyinSessionColumnLettersTest.theNineKeysLettersAreOfferedLastAndTakenOneByOne 0.0 s；PinyinSessionColumnLettersTest.theLettersSpeltOfferNoBlock 0.0 s；ColumnLettersUatTest.abdIsTypedALetterAtATime 0.3 s |
| T9-113 | 通过 | PinyinSessionColumnLettersTest.ingAndVbAreTypedALetterAtATime 0.0 s；ColumnLettersUatTest.ingAndVbAreTypedALetterAtATime 0.2 s |
| T9-114 | 通过 | PinyinSessionColumnLettersTest.backspaceGivesALetterBackAndNoneIsLearned 0.0 s；ColumnLettersUatTest.aLetterGoesBackAndNoneIsLearned 0.3 s |
| T9-12 | 通过 | NineKeysUatTest.keysThatMakeASyllableAreRead 0.2 s |
| T9-13 | 通过 | SettingsPagesUatTest.nineKeysLettersEdited 0.1 s |
| T9-15 | 通过 | HostCasesUatTest.nineKeysAKeyMissedIsTypedWhereTheRowIsTapped 0.2 s |
| T9-17 | 通过 | T9UatTest.aShortSwipeDownWithGlideOnIsATapOfTheKey 0.0 s |
| T9-18 | 通过 | T9UatTest.theNumberPadsDigitsAreDigitsNotTheNineKeys 0.0 s；NineKeysHostUatTest.theNumberPadsDigitsAreTypedOrPick 0.2 s |
| T9-19 | 通过 | NineKeysTapUatTest.withMultiTapOnOnesPunctuationCyclesAndAQuickSecondDigitIsItsLetter 0.1 s；NineKeysUatTest.withMultiTapAQuickSecondPressIsTheLetterLearnedWordOrNot 0.2 s |
| T9-19b | 通过 | NineKeysTapUatTest.afterADigitWithHalfWidthOnOnesSecondTapReplacesTheCommaTyped 0.3 s |
| T9-20 | 通过 | NineKeysUatTest.emojiOnTheNineKeys 0.2 s |
| T9-22 | 通过 | T9UatTest.aDigitSwipedUpWhileTypingPicksItsCandidate 0.0 s；NineKeysHostUatTest.theNumberPadsDigitsAreTypedOrPick 0.2 s；NineKeysHostUatTest.aSwipedDigitPicksItsCandidate 0.2 s |
| T9-23 | 通过 | T9UatTest.aLongPressedDigitWhileTyping 0.0 s；NineKeysHostUatTest.resetPutsTheFirstCandidateIn 0.2 s |
| T9-24 | 通过 | NineKeysTapUatTest.multiTapOffByDefaultOneIsACommaEachPress 0.1 s；NineKeysUatTest.twoQuickPressesAreTwoKeys 0.2 s |
| T9-25 | 通过 | NineKeysUatTest.aCharacterErasedIsNoWordBefore 0.2 s |
| T9-27 | 通过 | T9UatTest.aLongPressedSymbolAfterTheCandidate 0.0 s；NineKeysHostUatTest.aMarkWhileTypingCommitsTheCandidateThenTheChineseMark 0.2 s |
| T9-29 | 通过 | SettingsPagesUatTest.nineKeysLongPressesEdited 0.2 s；PopupKeyboardUiTest.aKeysOwnAloneGoesInWithItsSymbolsNoSlotLeftEmpty 0.0 s |
| T9-31 | 通过 | T9UatTest.nineKeysEnglishShiftAtASentencesStartOnceAndLocked 0.0 s；NineKeysUatTest.nineKeysEnglishTakesEachKeysCase 0.3 s |
| T9-32 | 通过 | NineKeysTapUatTest.englishsOneWithNothingTypedCyclesItsMarks 0.1 s；NineKeysUatTest.oneInAnEnglishWordIsAnApostrophe 0.1 s |
| T9-33 | 通过 | NineKeysTapUatTest.englishByMultiTapCommitsALetterAtATime 0.1 s；NineKeysUatTest.lettersTypedAtATimeLeaveEnglishNothingToOffer 0.2 s |
| T9-34 | 通过 | T9UatTest.anEmailFieldsColumn 0.0 s |
| T9-36 | 通过 | NineKeysTapUatTest.anEnglishWordIsEndedByEnterTheColumnZeroOrAHeldDigit 0.9 s；NineKeysUatTest.anEnglishWordGoesInBeforeEnterAMarkZeroOrAHeldDigit 0.9 s |
| T9-37 | 通过 | T9UatTest.nineKeysEnglishStaysOverARotation 0.0 s |
| T9-38 | 通过 | T9UatTest.anAddressFieldsColumn 0.0 s |
| T9-40 | 通过 | NineKeysUatTest.lettersPinnedSpellAWordNotInTheDictionaryAndItIsKept 0.1 s |
| T9-44 | 通过 | NineKeysTapUatTest.aFieldsFlagsDecideMultiTapOrSpelling 0.2 s |
| T9-45 | 通过 | T9UatTest.aPasswordFieldIsTheFullKeyboard 0.1 s |
| T9-46 | 通过 | NineKeysUatTest.switchingWhileTypingCommitsWhatIsTyped 0.3 s |
| T9-48 | 通过 | T9UatTest.theLongPressPopupIsSmall 0.1 s |
| T9-49 | 通过 | NineKeysTapUatTest.shiftEndsARunTheNextPressANewCapital 0.1 s |
| T9-56b | 通过 | NineKeysUatTest.aWordTypedTwiceInFullDigitsGoesThirdUnderAPart 0.3 s |
| T9-56c | 通过 | NineKeysUatTest.multiTapInFullLiftsAWordUnderPartDigits 0.2 s |
| T9-56d | 通过 | NineKeysUatTest.digitsInFullLiftAWordUnderPartMultiTap 0.3 s |
| T9-57 | 通过 | StrokeFilterUatTest.nineKeysWangThenADot 0.2 s |
| T9-58 | 通过 | T9UatTest.theGlobeGoesToEnglishOnItsOwnKeyboard 0.0 s |
| T9-59 | 通过 | NineKeysUatTest.zeroWhileTypingCommitsTheFirstThenZero 0.2 s |
| T9-60b | 通过 | PopupKeyboardUiTest.aGroupOfNoKeysOwnHasItsFirstAtTheEdge 0.0 s |
| T9-61 | 通过 | ZhuyinShortcutsUatTest.zhuyinNinesGroupsHaveNoneUntilOneIsSet 0.1 s；ZhuyinShortcutsUatTest.thePageHasZhuyinNinesTabBeforeDachens 0.1 s；ZhuyinKeyboardTest.theSymbolKeysAreNamedForTheirShortcuts 0.0 s；KeyShortcutPagesTest.zhuyinNinesGroupsAreNamedByTheirPlaceThreeARow 0.0 s |
| T9-62 | 通过 | PopupOverridesFragmentTest$Row.aDigitDeletedAndALetterMovedAreKept 0.1 s |
| T9-63 | 通过 | SettingsPagesUatTest.anEditedNineKeysLongPressKeepsItsLettersWhenTheyChange 0.3 s |
| T9-64 | 通过 | EnginesWordCardTest.theSameWordTypedAnyWayIsReadTheSame 0.0 s |
| T9-65 | 通过 | StrokeFilterUatTest.keyiThenAHengPutsTwoCharactersAloneRightAfterTheFirst 1.8 s |
| T9-66 | 通过 | NeighbourTouchTest.theNineKeysDigitsGoWithTheirPlaceButNotOneNorZero 0.2 s；NeighbourSlipTest.theNineKeysReadADigitAsTheOneItWasTappedTowards 0.0 s |
| T9-67 | 通过 | PinyinSessionSlipTest.theNineKeysCodeShowsTheSyllableAsMeant 0.0 s |
| T9-69 | 通过 | StrokeUatTest.theNineKeysOneStartsAStrokeAsTheLettersDoATapIsStillTheSeparator 0.1 s |
| T9-70 | 通过 | LatinOnKeysUatTest.chineseAndEnglishMixedOnEveryKeyboard 3.9 s |
| T9-71 | 通过 | OneCharTextCornerTest.aOneCharacterTextLooksAsTheFirstsBesideIt 0.0 s；OneCharTextCornerTest.aRealShortcutBesideItStaysTheFirstShortcut 0.0 s；OneCharTextCornerTest.crowdedOnANarrowKeyItTakesTheTextsLook 0.0 s |
| T9-72 | 通过 | ScrollColumnMenuTest.theEnglishNineKeysListIsItsOwn 0.1 s |
| T9-73 | 通过 | NineKeysUatTest.aSyllableTakenStillReadsTheFuzzyPairsOn 0.3 s |
| T9-74 | 通过 | NineKeysUatTest.lettersGlidedStillReadTheFuzzyPairsOn 0.5 s |
| T9-75 | 通过 | NineKeysUatTest.lettersMultiTappedStillReadTheFuzzyPairsOn 0.4 s |
| T9-76 | 通过 | NineKeysUatTest.lvTakenReadsLuUnderUV 0.3 s |
| T9-77 | 通过 | PinyinSessionLatinTest.aLetterTypedAsItselfOnTheNineKeysKeepsOnlyWordsWithIt 0.0 s |
| T9-78 | 通过 | SyllableOrderUatTest.theBarListsTheCodeLinesThenTheLongerOnEveryKeyboard 0.5 s |
| T9-79 | 通过 | SyllableOrderUatTest.aSyllableTakenGoesFirstOfItsLengthOnly 0.1 s |
| T9-85 | 通过 | NineSceneGesturesTest.theFiveTapsTheUsersLogLostTypeTheFourNow 0.1 s |
| T9-86 | 通过 | T9KeyboardTest.theLongPressedUIsChaiziOfTheNineKeysSession 0.0 s |
| TB-01 | 通过 | BarUatTest.toolbarWhenIdleCandidatesWhileTyping 0.1 s |
| TB-02 | 通过 | ToolbarUatTest.expandingTheToolbar 0.0 s；ToolbarSpacingUatTest.theBarsButtonsAreInSlotsOfOneWidthOpenOrShut 0.1 s；ToolbarSpacingUatTest.theBarsEndsStayAsTheToolbarOpensLandscape 0.0 s；ToolbarConfigTest.theBarIsSplitIntoEqualSlotsTheToolbarsOverflowInMore 0.0 s |
| TB-03 | 通过 | ToolbarUatTest.undoAndRedo 0.0 s |
| TB-04 | 通过 | ToolbarUatTest.theHideButtonPutsTheKeyboardAway 0.0 s |
| TB-05 | 通过 | BarUatTest.expandedCandidatesGridSelects 0.2 s |
| TB-06 | 通过 | ToolbarUatTest.editingPanelMovesAndSelects 0.1 s |
| TB-07 | 通过 | ToolbarUatTest.editingPanelSelectAllCutBack 0.1 s |
| TB-08 | 通过 | BarUatTest.clipboardEntryPastes 0.1 s |
| TB-09 | 通过 | ToolbarUatTest.justCopiedOnTheBar 0.1 s |
| TB-09a | 通过 | ClipboardSplitUatTest.theBarsSuggestionHeldIsSplitAndGoesBackToTheKeys 0.1 s；ClipboardSplitUatTest.theBarsSuggestionOfDotsIsNotSplit 0.1 s |
| TB-10 | 通过 | ToolbarUatTest.aFavoriteOutlivesTheLimit 0.3 s |
| TB-11 | 通过 | ToolbarUatTest.editingAndDeletingAnEntry 0.2 s |
| TB-13 | 通过 | ClipboardUatTest.aCopiedLinkLosesItsTrackingParameters 0.0 s |
| TB-14 | 通过 | ClipboardUatTest.historyOffKeepsNothing 0.0 s |
| TB-15 | 通过 | BarUatTest.theStatusPanelTurnsTraditionalOn 0.2 s；StatusPanelHostUatTest.traditionalOnTypesTraditional 0.2 s |
| TB-16 | 通过 | BarUatTest.theStatusPanelTurnsEnglishPunctuationOn 0.2 s；StatusPanelHostUatTest.englishPunctuationOnTypesAHalfWidthComma 0.1 s |
| TB-17 | 通过 | BarUatTest.theStatusPanelTurnsFullWidthOn 0.2 s；StatusPanelHostUatTest.fullWidthOnTypesAFullWidthDigitButNotInEnglish 0.2 s |
| TB-18 | 通过 | ToolbarUatTest.theStatusAreasWaysIntoTheSettings 0.2 s |
| TB-19 | 通过 | BarUatTest.englishsStatusPanelHasNoChineseToggles 0.5 s |
| TB-20 | 通过 | KeyboardStyleUatTest.normalAndOneHandedSlideTheSameView 0.0 s；ToolbarUatTest.oneHandedToASideAcrossAndBack 0.1 s |
| TB-21 | 通过 | ToolbarUatTest.oneHandedPanelsAsNarrow 0.1 s |
| TB-22 | 通过 | FloatingUatTest.theToolbarsOverflowIsInMoresPanelFloatingAndResizedToTheLeast 0.1 s；FloatingUatTest.theBarsEndsAreAllThereAndStayFloatingAndResizedToTheLeast 0.1 s；ToolbarConfigTest.theBarIsSplitIntoEqualSlotsTheToolbarsOverflowInMore 0.0 s |
| TB-23 | 通过 | FloatingUatTest.leftInACornerItIsThereNextTimeAndAfterARotation 0.2 s |
| TB-24 | 通过 | FloatingUatTest.theDockButtonPutsItBack 0.1 s；FloatingHandleTest.rightToLeftTheDockButtonStaysAtTheRightEnd 0.0 s |
| TB-25 | 通过 | ToolbarUatTest.aSumsResultOnTheBar 0.0 s |
| TB-26 | 通过 | KeyboardFieldsUatTest.theResultReplacesTheWholeSum 0.0 s |
| TB-28 | 通过 | ToolbarUatTest.copyingNothingLeavesTheCursor 0.0 s |
| TB-29 | 通过 | ToolbarUatTest.holdingTheCandidatesExpandButtonHides 0.1 s |
| TB-30 | 通过 | ToolbarUatTest.copyAndCutSaidNothingToCopySaid 0.1 s；EditingLagUatTest.copyWithTheSelectionReportLagging 0.1 s |
| TB-31 | 通过 | ToolbarUatTest.pasteStaysInTheClipboardWhenSoSet 0.1 s |
| TB-32 | 通过 | FloatingUatTest.squareKeysASquareFloatingKeyboard 0.1 s |
| TB-33 | 通过 | ToolbarUatTest.clearingRecentAskedUndoneFavoritesStay 0.2 s |
| TB-34 | 通过 | FloatingUatTest.theDockingZoneShownAndDroppedIn 0.1 s；FloatingUatTest.aboveAButtonBarTheMarkKeepsABandOfItsOwn 0.0 s |
| TB-35 | 通过 | FloatingUatTest.theHandleOnTop 0.1 s |
| TB-351 | 通过 | TypedPairsUatTest.aPasteGoesInAsItIs 0.1 s |
| TB-352 | 通过 | ClipboardSearchUatTest.lockedTheEnterKeyPutsPastesOnLinesOfTheirOwn 0.2 s；ClipboardSearchUatTest.aFieldOfOneLinesEnterKeyIsReturn 0.1 s |
| TB-355 | 通过 | ToolbarCursorUatTest.theArrowsMoveTheCursorACharacterAndGoOnHeld 0.0 s |
| TB-36 | 通过 | FloatingUatTest.aSecondFingerInTheZoneKeepsItFloating 0.1 s |
| TB-37 | 通过 | FloatingUatTest.thePreviewsLettersAsLargeWhileFloating 0.2 s |
| TB-370 | 通过 | FeedbackButtonsUatTest.theBarsSoundAndVibrationFlipTheSettingsAndSaySo 0.1 s；FeedbackButtonsUatTest.withTheSystemsOffFollowingItIsDrawnOffAndTheFirstTapTurnsItOn 0.1 s |
| TB-371 | 通过 | FloatingUatTest.turnedItGoesDownToTheGestureBarsFrameAndTheMarkGoesOverTheFrame 0.1 s |
| TB-39 | 通过 | FloatingUatTest.atTheTopTheUndoIsBelowAndTappable 0.1 s；FloatingUatTest.landscapeAsTallAsTheScreenTheUndoStillShown 0.1 s |
| TB-40 | 通过 | ToolbarUatTest.justCopiedGoneAfterThirtySeconds 0.0 s |
| TB-42 | 通过 | ToolbarUatTest.theToolbarButtonsPageSetsTheBar 0.2 s；ToolbarUatTest.theToolbarButtonsPageResetsAndKeepsTheVoice 0.1 s |
| TB-43 | 通过 | ToolbarSituationsUatTest.thePanelsTogglesOnTheBar 0.0 s；KeyboardPickerUatTest.theKeyboardButtonOnTheBarIsThePanelsPicker 0.1 s；ToolbarUatTest.thePanelsOthersOnTheBar 0.1 s；ToolbarUatTest.floatingTheBarFitsAndHasNoOneHanded 0.0 s |
| TB-44 | 通过 | ToolbarUatTest.aPieceOfAnEntryCommittedAlone 0.1 s |
| TB-45 | 通过 | ClipboardLimitUatTest.unlimitedIsTheLimitsButtonAndLoweringAsksFirst 1.6 s |
| TB-46 | 通过 | ToolbarUatTest.piecesPickedByTapsCommittedInTapOrder 0.1 s |
| TB-47 | 通过 | KeyboardPickerUatTest.eachInputMethodsKeyboardsPickedFromTheStatusArea 0.4 s |
| TB-48 | 通过 | ClipboardSplitUatTest.aLongEntrySplitsItsStartAndADottedOneNotAtAll 0.4 s |
| TB-49 | 通过 | ClipboardSplitUatTest.piecesPickedBySweepingAcross 0.2 s |
| TB-50 | 通过 | ClipboardOrderUatTest.entriesPastedFromThePanelMoveFirstWhenItCloses 0.2 s；ClipboardOrderUatTest.entriesPastedBeforeTheScreenTurnsMoveFirstToo 0.2 s；ClipboardDaoTest.aRecentEntryUsedComesFirstOfTheRecentAFavouriteStays 0.0 s |
| TB-50a | 通过 | ClipboardOrderUatTest.withTheSwitchOffNothingPastedMoves 0.2 s；ClipboardOrderUatTest.theBarsSuggestionAndTheSplitsCommitMoveFirstToo 0.2 s |
| TB-52 | 通过 | BarUatTest.theToolbarExpandedOverAClipStaysExpanded 0.1 s |
| TB-55 | 通过 | HandwritingUatTest.theToolbarsButtonTurnsHandwritingOffAndOn 0.0 s；ToolbarConfigTest.handwritingIsPinnedByDefaultAndGreyedWhereItDoesNotWrite 0.0 s |
| TB-56 | 通过 | BarToolbarThemeTest.theToolbarAndTheCodeAreTheThemes 0.0 s |
| TB-57 | 通过 | FloatingUatTest.theBarsEndsAreAllThereAndStayFloatingAndResizedToTheLeast 0.1 s；ToolbarConfigTest.everyPinnedOneStaysAtTheRight 0.0 s |
| TB-58 | 通过 | FloatingUatTest.resizedAllOfItIsAsMuchBiggerOrSmallerTheBarsOnlyWider 0.1 s；FloatingUatTest.atTheBottomWhereItFirstFloatsItGrowsUpItsBottomRightStaying 0.1 s；FloatingUatTest.theStripOnTopAtTheTopItGrowsDownItsTopRightStaying 0.1 s；FloatingUatTest.theResizeArrowPointsTheWayItGrows 0.1 s；FloatingUatTest.theResizeArrowWithTheStripOnTop 0.1 s；FloatingKeyboardTest.atTheRoomsEdgeOnTheStripsSideItGrowsTheOtherWay 0.0 s |
| TB-59 | 通过 | FloatingUatTest.resizedNoSmallerThan260NorPastTheScreen 0.1 s；FloatingKeyboardTest.aResizeStopsAtItsBoundsAndTheScreensEdgesAndSaysSo 0.0 s |
| TB-60 | 通过 | FloatingUatTest.uprightAndTurnedEachTheirOwnSize 0.2 s |
| TB-61 | 通过 | FloatingUatTest.itsSizeIsKeptShownAgainAndDockedAndFloatingAgain 0.1 s；FloatingStoreTest.neverKeptEitherWayItIsWhere060LeftIt 0.0 s；FloatingKeyboardTest.neverResizedItIsAsItWas 0.0 s |
| TB-62 | 通过 | KeyHandwritingUatTest.resizedWhileWritingThePieceIsDoneItsReadingStays 0.1 s；FloatingUatTest.resizedWhileTypingWhatIsTypedStays 0.1 s |
| TB-63 | 通过 | FloatingUatTest.talkBacksBiggerAndSmallerATenthEachAndSaidAtTheLimit 0.1 s；BarIconsThemeTest.thePanelsButtonsDoingACommandsJobAreTheThemes 0.2 s |
| TB-64 | 通过 | BarIconsThemeTest.aToggleOnDrawsItsIconInTheSelectedColour 0.1 s；BarIconsThemeTest.tradSimpsTwoStatesAreTwoNames 0.2 s；BarIconsThemeTest.aThemesIconNotReadYetIsNothingTillItIsNeverTheAppsFirst 0.1 s |
| TB-65 | 通过 | KeyboardStyleUatTest.fromTheBarTheFocusIsOnTheNewViewsOneHandedButton 0.1 s；KeyboardStyleUatTest.theBarsOneHandedWhereSplitNotWhereFloating 0.1 s |
| TB-66 | 通过 | AppPrefsTest.aBarArrangedBeforeHandwritingGetsIt 0.0 s；ToolbarConfigTest.aBarArrangedBeforeHandwritingGetsItAfterTheEmoji 0.0 s |
| TB-67 | 通过 | ToolbarMoreUatTest.handwritingInMoresPanelIsGreyedAndLitAsOnTheBar 0.1 s；ToolbarSpacingUatTest.englishGreysHandwritingInItsPlaceAndNothingMoves 0.0 s；ToolbarConfigTest.handwritingIsPinnedByDefaultAndGreyedWhereItDoesNotWrite 0.0 s |
| TB-68 | 通过 | ToolbarMoreUatTest.theSmallestBarsMiddleHoldsAClipAndASum 0.1 s；ToolbarUatTest.theToolbarButtonsPageSetsTheBar 0.2 s；FloatingUatTest.theToolbarsOverflowIsInMoresPanelFloatingAndResizedToTheLeast 0.1 s |
| TB-69 | 通过 | ToolbarMoreUatTest.aToolbarWithNothingToShowHasMoreForTheMenuKey 0.1 s；ToolbarConfigTest.aToolbarWithNothingToShowIsMoreAlone 0.0 s |
| TB-70 | 通过 | ClipboardFavoritesUatTest.aFavouriteIsMadeFrom最近AndPastedFrom收藏 0.1 s |
| TB-71 | 通过 | ClipboardFavoritesUatTest.deletingAndClearing最近LeaveTheFavourites 0.2 s |
| TB-72 | 通过 | ClipboardFavoritesUatTest.unfavouritingTakesTheCopyOrMovesTheOnlyOneTo最近AndIsUndone 0.3 s |
| TB-73 | 通过 | ClipboardFavoritesUatTest.movedFirstAlreadyThereAndASensitiveOneSaid 0.3 s |
| TB-74 | 通过 | ClipboardFavoritesUatTest.thePanelOpensWhereItWasLeftUnlessSomethingWasCopied 0.2 s |
| TB-75 | 通过 | ClipboardFavoritesUatTest.withTheHistoryOffTheFavouritesStillPaste 0.3 s；ClipboardFavoritesUatTest.withTheHistoryOffUnfavouritingTheOnlyCopyDeletesItSaidAndUndone 0.3 s；ClipboardFavoritesUatTest.theEmptyFavouritesSayHowToGetOneWithTheHistoryOffOrALimitOf0 0.1 s；ClipboardFavoritesUatTest.theEmptyFavouritesHintFollowsALimitChangedWhileOpen 0.1 s；AppPrefsTest.withTheHistoryOffWhatAlsoRulesTheFavouritesStaysSettable 0.0 s |
| TB-76 | 通过 | ClipboardFavoritesUatTest.anUpgradesPinsAreSaidMovedOnce 0.1 s；ClipboardFavoritesUatTest.anInstallWithNoPinsIsNeverToldTheyMoved 0.2 s；ClipboardFavoritesUatTest.anUpgradesPinsAreSaidMovedOnceCountedNotBefore 0.1 s |
| TB-77 | 通过 | ClipboardSplitUatTest.lockedTheSplitsCommitStaysOnItsPieces 0.1 s；ClipboardSearchUatTest.lockedSeveralPasteInARowUnlockedATapGoesBack 0.1 s；BarIconsThemeTest.theClipboardBarsLockAndMagnifierAreTheThemes 0.1 s |
| TB-78 | 通过 | ClipboardSearchUatTest.theLockLastsWhileTheKeysAreUpAndOpensAgainUnlockedOnceHidden 0.2 s |
| TB-79 | 通过 | ClipboardSearchUatTest.noLockWith粘贴后回到键盘Off 0.1 s |
| TB-80 | 通过 | ClipboardSearchUatTest.aSearchByPinyinFindsInBothPagesAndATapPastesAndGoesBack 0.3 s；ClipboardSearchUatTest.readingsThatCannotBeSpelledLeaveTheLatinLettersToFind 0.1 s |
| TB-81 | 通过 | ClipboardSearchUatTest.nothingFoundSaidBackspaceOnAnEmptyQueryDeletesInTheField返回Closes 0.2 s |
| TB-82 | 通过 | ClipboardSearchUatTest.lockedTheSearchStaysOpenForTheNextResult 0.2 s |
| TB-83 | 通过 | ClipboardSearchUatTest.hiddenSensitiveOnesAndWithTheHistoryOff最近AreNotSearched 0.2 s |
| TB-84 | 通过 | ClipboardSearchUatTest.oneHandedInEnglishTheBarHoldsTheTabsSearchTrashAndLock 0.2 s；ClipboardSearchUatTest.inLandscapeAResultFitsTheRow 0.3 s |
| TB-85 | 通过 | ClipboardSearchUatTest.lockedSeveralPasteInARowUnlockedATapGoesBack 0.1 s；ClipboardSearchUatTest.aSearchByPinyinFindsInBothPagesAndATapPastesAndGoesBack 0.3 s；ClipboardSearchUatTest.nothingFoundSaidBackspaceOnAnEmptyQueryDeletesInTheField返回Closes 0.2 s |
| TB-86 | 通过 | BarUatTest.theExpandButtonStaysAtTheFarRight 0.1 s；HandwritingUatTest.withHandwritingOnNoBarButtonMovesAsPredictionsCome 0.0 s |
| TB-87 | 通过 | WordHintUatTest.aTapTypesLetterByLetterAnotherWordsAgain 0.3 s；WordHintUatTest.setOnTheSettingsPageTheButtonFollowsWithTheKeyboardUp 0.2 s；WordHintUatTest.inThePanelItsStateIsItsPicture 0.2 s；WordHintTest.aTapFlipsTheEnglishPagesSwitch 0.0 s；WordHintTest.itComesInHiddenBeforeTheDividerOnABarArrangedBefore 0.0 s |
| TB-88 | 通过 | WordHintUatTest.midWordWhatIsTypedStaysAsTyped 0.3 s |
| TB-89 | 通过 | WordHintUatTest.englishsAloneAndNotWhereItNeverSuggests 0.5 s；WordHintUatTest.theToolbarButtonsPageSaysWhatItDoes 0.0 s；WordHintTest.offeredInEnglishAloneAndNotWhereItNeverSuggests 0.0 s；WordHintTest.hiddenWhereNotOfferedLikeAnySituationalButton 0.0 s |
| TB-90 | 通过 | BarUatTest.loginsTakeTheRightsButtonsRoomAndTheEndOneStays 0.1 s；InlineSuggestionsUiTest.theChipsStripHasNoScrollbar 1.6 s |
| TB-91 | 通过 | FloatingHandleTest.onlyADragPastTheSlopMovesItAndOnTopTheBarsEdgeIsLeftAlone 0.1 s |
| TB-92 | 通过 | ToolbarSituationsUatTest.fullWidthAndPunctuationOnTheBarFollowTheEngine 0.0 s；ToolbarConfigTest.fullWidthAndPunctuationComeUntickedAndShowWhereTheEngineHasThem 0.0 s |
| TBL-01 | 通过 | OtherInputMethodsUatTest.wubiFirstLevelShortCodes 0.1 s |
| TBL-02 | 通过 | OtherInputMethodsUatTest.wubiFourCodesWithOneCharacterCommitIt 0.1 s |
| TBL-03 | 通过 | TablesUatTest.fullCodeThenAnotherKeyCommitsTheFirst 0.1 s |
| TBL-04 | 通过 | TablesUatTest.autoCommitOff 0.1 s |
| TBL-05 | 通过 | TablesUatTest.anEmptyCodeIsDroppedByTheNextKey 0.1 s |
| TBL-06 | 通过 | TablesUatTest.codeHintsByDefault 0.1 s |
| TBL-07 | 通过 | TablesUatTest.codeHintsOff 0.1 s |
| TBL-08 | 通过 | TablesUatTest.wubiZLooksUpByPinyin 0.1 s |
| TBL-09 | 通过 | TablesUatTest.wubiZIsAWildcard 0.1 s |
| TBL-10 | 通过 | OtherInputMethodsUatTest.wubiAWord 0.0 s |
| TBL-11 | 通过 | TableWordOfferUatTest.anOfferGoesUpAfterThePauseAndATapRemembersIt 0.1 s；TableWordLearningTest.aLoneCodeTakesTheRememberedWordAndNothingElse 0.0 s；TablesUatTest.aCharacterAtATimeIsOfferedAndKeptOnATap 0.1 s |
| TBL-11a | 通过 | TableWordOfferUatTest.noOfferWhileAFingerIsDownOverAnotherNoticeOrOnceWithdrawn 0.1 s；TableWordLearningTest.aFieldThatDoesNotReadIsOfferedNothing 0.0 s；TablesUatTest.untappedNothingIsKept 0.1 s |
| TBL-11b | 通过 | TableWordOfferUatTest.noOfferWhileAFingerIsDownOverAnotherNoticeOrOnceWithdrawn 0.1 s；TableWordOfferUatTest.anOfferGoneWithinASecondIsNotToldSeen 0.1 s；TableWordLearningTest.anOfferGoneWithinASecondIsOfferedAgainInTheField 0.0 s；TableWordLearningTest.anOfferNeverShownIsOfferedAgain 0.0 s；TableWordLearningTest.aWordALoneShorterCodeCommitsFirstIsNotOffered 0.0 s |
| TBL-11c | 通过 | LearnLogTest.anOlderForgetReplayedStillDropsATablesWord 0.0 s；ClearRecentTableWordsTest.theWordsATableRememberedMeanwhileGoAndOlderOnesStay 0.0 s；TableRegistryTest.aRememberedWordIsDeletedNotForgotten 0.0 s；TablesUatTest.tappedByMistakeUndoneByBackspaceOrUndo 0.3 s |
| TBL-11d | 通过 | TablesUatTest.rememberedRanksAsPinyinsWords 0.2 s |
| TBL-11e | 通过 | TablesUatTest.wubiPinyinsPinyinCharactersCountToo 0.1 s |
| TBL-11f | 通过 | TableWordLearningTest.aTableWithNoRulesOffersNone 0.0 s；TableWordLearningTest.erbisSemicolonInACodeEndsNoRun 0.0 s；TablesUatTest.erbiOffersByItsRules 0.1 s |
| TBL-12 | 通过 | TablesSettingsUatTest.aWordATableCannotTypeSaysWhichWordCommitsFirst 0.3 s；EnginesWubi98Test.aWordCutShortIn98IsToldUnderWubi 0.0 s；TableRegistryTest.aWordAShorterLoneCodeCommitsFirstIsToldWithThatWord 0.0 s；TableRegistryTest.aShorterCodeThatNoLongerCommitsItselfIsNoBar 0.0 s；TableRegistryTest.aUsersWordUnderTheShorterCodeJoinsItsLoneWord 0.0 s；TableRegistryTest.theLoneCodeFollowsTheAddedWordDeletedPutBackAndCleared 0.0 s；TableHabitsTest.aWordOfTheUsersOwnTakesAUniqueFullCodeWhichNoLongerCommitsItself 0.0 s；TablesUatTest.aPinyinWordJoinsATablesOnlyCode 0.2 s |
| TBL-12b | 通过 | TableHabitsTest.anImportedWordNeverTakesAUniqueFullCodesPlace 0.0 s；TablesUatTest.importedWordsAfterTheTablesOwnNotOnItsOnlyCode 0.4 s |
| TBL-14 | 通过 | TablesUatTest.noOrderByUseOnANewInstall 0.1 s |
| TBL-15 | 通过 | TablesUatTest.orderByUseOnPinyinUntouchedThenTheTablesOrderBack 0.1 s |
| TBL-16 | 通过 | TablesUatTest.aTablesCommitPredicts 0.1 s |
| TBL-18 | 通过 | TablesUatTest.erbiBracketLooksUpByPinyin 0.1 s |
| TBL-19 | 通过 | OtherInputMethodsUatTest.cangjie 0.1 s |
| TBL-21 | 通过 | TablesUatTest.ziranmaTable 0.1 s |
| TBL-22 | 通过 | OtherInputMethodsUatTest.wubiAndPinyinMixed 0.1 s；TablesUatTest.theLookUpKeyLooksUpByPinyinTillPressedAgain 1.2 s |
| TBL-24 | 通过 | HostCasesUatTest.aCodeMistypedInTheMiddleIsFixedWhereTheRowIsTapped 0.1 s |
| TBL-27 | 通过 | TablesUatTest.wubiEmoji 0.1 s |
| TBL-28 | 通过 | TablesUatTest.everyTableHasEmojiAfterASwitchAndARestart 0.2 s |
| TBL-36 | 通过 | TablesUatTest.aBlockInATableIsForThatCodeListedAndRestored 0.1 s |
| TBL-45 | 通过 | TablesUatTest.cangjieAndErbiStarIsAWildcard 0.7 s |
| TBL-46 | 通过 | TablesKeysUatTest.cangjieKeysShowItsRoots 0.1 s；TablesUatTest.cangjiesCodeIsShownInItsRoots 0.1 s |
| TBL-47 | 通过 | TablesKeysUatTest.theLookUpKeyIsInShiftsPlaceAndDarkWhileOn 0.1 s；TablesUatTest.theLookUpKeyLooksUpByPinyinTillPressedAgain 1.2 s |
| TBL-47a | 通过 | TablesKeysUatTest.wubiHasShiftWhereTheLookUpKeyWas 0.1 s；TableWordLearningTest.aCapitalLetterGoesInAsItIsAndEndsTheRun 0.0 s |
| TBL-48 | 通过 | TablesKeysUatTest.returnSaysConfirmWhileATableHasACode 0.1 s |
| TBL-49 | 通过 | TablesKeysUatTest.wubiKeysShowNamesOrAllRoots 0.1 s；TablesKeysUatTest.anotherTablesRootsRelabelTheKeys 0.1 s |
| TBL-50 | 通过 | TablesKeysUatTest.erbisSemicolonHasAKey 0.0 s；TablesUatTest.erbisSemicolonTypesItsCode 0.1 s |
| TBL-51 | 通过 | TablesKeysUatTest.wubisAllRootsAreItsNamesAtCompact 0.1 s；TableRootsTest.atCompactAllTheRootsAreShownAsTheirNames 0.0 s |
| TBL-53 | 通过 | EnginesWordCardTest.aTablesCandidateIsReadByItsText 0.0 s；WordCardUatTest.theExamplesReadAsTheDesignHasThem 0.7 s |
| TBL-54 | 通过 | EnginesTableSlipTest.aCodeReadFromASlipWaitsThenTheNextKeyThatCannotGoOnCommitsIt 0.0 s；TableSlipTest.aKeyThatMakesAnEmptyCodeIsReadAsTheOneItsTapLeansTo 0.0 s；TableSlipTest.theNearestKeyThatLeadsOnIsTaken 0.0 s；TableSlipTest.aCodeReadFromASlipWithOneCandidateIsCommittedByAKeyThatCannotGoOn 0.0 s；TableSlipTest.everyKeyReadKeepsItsMarkWhenAnotherGoes 0.0 s；TableSlipTest.aCodeReadFromASlipWaitsOnlyWhereItWouldHaveCommittedItself 0.0 s；TableSlipTest.theKeyAfterAWaitingCodeIsReadAsAToppingKeyIs 0.0 s；TableSlipTest.aWaitingCodeIsCommittedByPunctuationASpaceOrASelectionKeyAsAnyCode 0.0 s；TableSlipTest.erbiNeverTopsAndItsPinyinKeyIsNeverRead 0.0 s；TableSlipTest.aKeyPutInMidCodeIsNeverReadAndMovesTheMarks 0.0 s；TableSlipTest.noKeyIsReadAsASelectionKeyNorAnEndKey 0.0 s；TableSlipUatTest.cangjiesEmptyCodeIsReadAsTheKeyTheTapLeansTo 0.1 s；TableSlipUatTest.cangjiesLoneCodeReadFromASlipWaitsForTheNextKey 0.1 s |
| TBL-55 | 通过 | TableSlipTest.aCodeWithEntriesIsNeverChanged 0.0 s；TableSlipTest.aCodesFirstKeyIsNeverRead 0.0 s；TableSlipTest.aFullCodesNextKeyStartsTheNextCode 0.0 s；TableSlipTest.theWildcardIsNeverReadAsAnotherKey 0.0 s；TableSlipTest.aKeyAfterAWholeCodeIsReadOnlyAtTheEdge 0.0 s；TableSlipTest.aKeyIsNeverReadAsOneLeadingToTheTextItWouldCommit 0.0 s；TableSlipTest.aKeyAfterAWholeCodeIsReadOnlyForACodeTheWordModelWeighsAsMuch 0.0 s；TableSlipTest.aCodeWithAKeyReadAsItsNeighbourNeverCommitsItself 0.0 s；TableSlipTest.aWaitingCodeIsCommittedOnceWhereTheTableTops 0.0 s；TableSlipTest.ziranmaTopsAsWubiDoes 0.0 s；TableSlipTest.wubiPinyinReadsNoKeyAsOneLeadingToPinyinAlone 0.0 s；TableSlipUatTest.wubisToppingKeyIsReadOnlyAtTheEdge 0.2 s |
| TBL-56 | 通过 | EnginesTableSlipTest.aSlipIntoAnEmptyCodeIsReadAsTheKeyMeantUnlessSlipsAreOff 0.0 s；TableSlipUatTest.slipsOffLeaveTheEmptyCodeToBeDropped 0.1 s |
| TBL-57 | 通过 | TableHabitsTest.withOrderByUseTheUsersWordOnAUniqueCodeRisesAsAnyOther 0.0 s；TablesUatTest.withOrderByUseTheUsersWordOnAnOnlyCodeRises 0.1 s |
| TBL-58 | 通过 | TableHabitsTest.withOrderByUseOffTheUsersWordOnAUniqueCodeStaysSecondAndTheTablesCommitsByAnyKey 0.0 s；TablesUatTest.withOrderByUseOffTheUsersWordOnAnOnlyCodeStaysSecond 0.1 s |
| TBL-59 | 通过 | TablesUatTest.aWordWhosePrefixLeadsNowhereIsOfferedAndThenCommitsItself 0.1 s |
| TBL-60 | 通过 | TableHabitsTest.aLongerCodesWordPickedUnderAPrefix 0.0 s；TablesUatTest.withOrderByUseALongerWordPickedUnderAPrefixComesFirstThere 0.1 s |
| TBL-62 | 通过 | ShuangpinLatinUatTest.tablesOfferNoLatinWords 1.2 s |
| TBL-63 | 通过 | StrokeKeyboardTest.idleAndTypingLight 0.1 s；StrokeKeyboardTest.idleAndTypingDark 0.1 s；StrokeKeyboardTest.zeroIsStrokesOwnCode 0.1 s；EnginesStrokeInputTest.theScreensZeroEndsTheInputEachPartsFirstGoingInBeforeIt 0.0 s；StrokeInputUatTest.aCharacterByItsStrokesAndTheTwoKeysIdleTypeThemselves 0.5 s |
| TBL-64 | 通过 | StrokeInputUatTest.aWordByTheFirstStrokesOfEachCharacter 1.2 s |
| TBL-65 | 通过 | StrokeInputUatTest.aStrokeNotKnownIsAWildcard 0.5 s |
| TBL-66 | 通过 | StrokeWordOfferUatTest.theOfferGoesUpOverTheStrokeKeysWithoutACode 0.9 s；StrokeInputUatTest.aWordTypedACharacterAtATimeIsRememberedAndPinyinTypesIt 0.5 s |
| TBL-67 | 通过 | StrokeSessionTest.picks are learned under the strokes and reorder them, none under a wildcard 0.0 s；StrokeSessionTest.调频 off keeps the order, pins and blocks still hold 0.0 s |
| TBL-68 | 通过 | StrokeKeyboardTest.theThreeByThreeHoldsAndSwipesAsTheNineKeysOfItsPlaces 0.1 s；StrokeKeyboardTest.aHeldStarOrQuoteWhileTypingIsTheWildcardOrSeparator 0.1 s；SwipeSlotsTest.theCommaAndTheFullStopTypeACharacter 0.0 s；KeyResolverTest.strokesKeysAreTheNineKeysOfTheirPlacesAsBuiltInAndTheirOwn 0.0 s |
| TBL-69 | 通过 | PopupOverridesLayoutTabTest.strokeHasATabOfItsOwnKeysWhileItIsAdded 0.1 s；SettingsIndexTest.strokesKeysTabIsFoundAndSaidNotAddedWhileItIsNot 0.0 s；SettingsPagesTest.strokesTabIsRevealedOnceStrokeIsAdded 0.2 s；KeyShortcutPagesTest.strokesTabIsItsThreeByThreeAsTheKeyboardShowsIt 0.0 s |
| TBL-70 | 通过 | KeyListsUpgradeTest.aBackupCopiesTheNineKeysToStrokesOnceOrKeepsStrokesOwn 0.3 s；RenamedKeysTest.strokesKeysTakeTheNineKeysSettingsOnce 0.0 s；RenamedKeysTest.strokesZeroTakesTheNineKeysZeroOnceEvenAfterThe3x3 0.0 s |
| TBL-71 | 通过 | StrokeIndexTest.words go by the score given, each asked once as the buckets are made 0.0 s；StrokeIndexTest.a word scores as split where likelier, else whole, one past the model's as unknown 0.0 s；StrokeInputUatTest.aWordTheDictionaryHasNotWholeIsComposedAndTheFirstCharacterFollowsTheWords 0.5 s；StrokeInputUatTest.aWordTheModelMostlySplitsStillLeadsItsStrokes 0.5 s |
| TBL-80 | 通过 | EnginesWubi98Test.wubiTypes98sCodesWhere98IsChosenWithItsRoots 0.0 s；TablesWubi98UatTest.wubi98TypesItsOwnCodes 0.1 s |
| TBL-82 | 通过 | EnginesWubi98Test.zLooksUpByPinyinWith98sCodes 0.0 s；TablesWubi98UatTest.wubi98LooksUpByPinyinWithItsCodes 0.1 s |
| TBL-83 | 通过 | EnginesWubi98Test.whatIsLearnedUnderACodeIsEachVersions 0.0 s |
| TBL-84 | 通过 | EnginesWubi98Test.aRememberedWordIsItsVersions 0.0 s |
| TBL-85 | 通过 | TablesWubi98UatTest.wubiPinyin98MixesPinyinIn 0.1 s |
| TBL-86 | 通过 | TableDemoteTest.aDemotedWordGoesPastTheFirstPageTillPicked 0.0 s；DemoteUatTest.tablesAndStrokesDemoteTillPicked 1.1 s |
| TBL-87 | 通过 | StrokeDemoteTest.aDemotedWordGoesPastTheFirstPageTillPicked 0.0 s；DemoteUatTest.tablesAndStrokesDemoteTillPicked 1.1 s |
| TBL-88 | 通过 | EnginesTableSlipTest.theKeyReadAsItsNeighbourIsMarkedInTheRootsShown 0.0 s；TableSlipTest.theCodeRowMarksEachKeyReadAsItsNeighbour 0.0 s |
| TBL-91 | 通过 | TablesUatTest.aLoneFullCodeWaitsForTheNextCodesFirstKey 0.1 s |
| TBL-92 | 通过 | StrokeIndexTest.words past four characters are one list walked likeliest first, up to twelve 0.0 s；StrokeSessionTest.words the user added by hand are typed a part a character, up to twelve, read anew as they change 0.0 s；StrokeSessionTest.a word put in whole leads after under any strokes of its characters, the most used first 0.0 s |
| TBL-94 | 通过 | FilterBarUatTest.aTableHasStrokesAloneStrokeNoneAndEnglishNoBar 0.2 s |
| TBL-95 | 通过 | StrokeInputUatTest.aCharacterIsTypedByTheMainlandsOrderAloneNotTaiwans 0.5 s |
| TBL-96 | 通过 | StrokeInputUatTest.aCharacterOfTheTablePastTheBmpIsTyped 0.5 s |
| VO-01 | 通过 | VoiceHoldUatTest.theFirstHoldAsksForTheMicrophone 0.0 s |
| VO-02 | 通过 | VoiceHoldUatTest.floatingTheCardGoesWithTheKeyboard 0.0 s；VoiceHoldUatTest.whatIsSaidShowsThenIsTyped 0.1 s |
| VO-03 | 通过 | VoiceHoldUatTest.onAScaledKeyboardTheCancelDistanceIsTheKeyboardAsSeen 0.0 s；VoiceHoldUatTest.slidingUpDropsIt 0.0 s |
| VO-04 | 通过 | VoiceTapUatTest.tappingTheMicrophoneTalksTillItIsTappedAgain 0.0 s；VoiceTapUatTest.tappingTheMaskStopsIt 0.0 s；VoiceTapUatTest.floatingTheMaskGoesWithTheKeyboard 0.0 s；VoiceTapUatTest.floatingDraggingItsHandleTalksOn 0.0 s；VoiceTapUatTest.startedFromAShortcutTheMicrophoneStillStopsItOnce 0.0 s；VoiceWaveViewTest.talkingTheBarsAreDrawnAtMostThirtyTimesASecond 0.0 s；VoiceWaveViewTest.quietTheDotsAreNotRedrawn 0.0 s；VoiceWaveViewTest.stoppedTheBarsSettleAndStop 0.0 s；VoiceWaveViewTest.talkingAgainAfterSettlingTheBarsEaseIn 0.0 s；VoiceWaveViewTest.detachedWhileTalkingNothingIsLeftQueued 0.0 s |
| VO-05 | 通过 | VoiceTapUatTest.theMaskHasNoEnterStoppedTheKeyboardsSendsIt 0.0 s；VoiceGlassTest.aBoxBlurAveragesItsNeighboursAndHoldsTheEdges 0.0 s；VoiceGlassTest.theSmallPictureCoversTheCard 0.0 s；VoiceGlassTest.whatIsUnderTheCardIsTakenWhereItIs 0.0 s；VoiceGlassTest.childrenAreTakenAsTheyAreSeen 0.0 s；VoiceGlassTest.drawnBackItsCornersAreTheBoardsUnderThem 0.0 s |
| VO-06 | 通过 | VoiceHoldUatTest.numbersAreWrittenInDigits 0.0 s；VoiceHoldUatTest.aTaggerFailingTypesTheRawText 0.1 s；ChineseNumbersTest.digitsAreDigitByDigit 0.0 s；ChineseNumbersTest.whatDoesNotReadAsItsKindStaysAsSaid 0.0 s |
| VO-07 | 通过 | VoiceHoldUatTest.wordsWithNumeralsAreLeftAlone 0.0 s |
| VO-08 | 通过 | VoiceHoldUatTest.englishInChineseIsTypedAsWritten 0.1 s |
| VO-09 | 通过 | VoiceHoldUatTest.aCoughTypesNothing 0.0 s |
| VO-10 | 通过 | VoiceUatTest.aBlockedWordIsNotTypedFromVoice 0.0 s |
| VO-11 | 通过 | VoiceKeyboardUatTest.aPasswordFieldHasNoVoice 0.0 s |
| VO-12 | 通过 | VoiceLeaveUatTest.heldAndLeftWhileTheRunIsBusyWhatWasHeardIsTyped 0.3 s；VoiceHoldUatTest.inputRestartedInTheSameFieldWhileHoldingKeepsWhatIsSaid 0.1 s；VoiceHoldUatTest.onlyTheFieldItWasSaidForGetsIt 0.3 s；VoiceHoldUatTest.whatWasHeardBeforeAnotherFieldGoesIntoTheFirst 0.0 s；VoiceHoldUatTest.theViewsMadeAnewWhileHoldingTypeWhatWasHeardOnce 0.1 s；VoiceHoldUatTest.theScreenTurnedWhileHoldingTypesWhatWasHeardOnce 0.0 s；VoiceHoldUatTest.theKeyboardHiddenWhileHoldingTypesWhatWasHeardOnce 0.0 s；VoiceHoldUatTest.theKeyboardHiddenAfterTheLiftStillTypesTheTail 0.0 s；VoiceHoldUatTest.anotherFieldWhileInTheCancelZoneTypesNothing 0.0 s |
| VO-13 | 通过 | VoiceHoldUatTest.holdingTheSpaceForThePickerDoesNotTalk 0.1 s |
| VO-14 | 通过 | VoiceUatTest.aWordAddedByHandIsListenedForHardest 0.0 s |
| VO-15 | 通过 | LicensePageUatTest.theVoiceModelsDataIsCredited 0.1 s |
| VO-16 | 通过 | VoiceHoldUatTest.holdingAgainWhileDidntCatchThatShowsListens 0.0 s |
| VO-17 | 通过 | VoiceUatTest.onlyTheWordAddedIsListenedFor 0.0 s |
| VO-18 | 通过 | VoiceUatTest.anImportedWordIsNotListenedForTillAddedByHand 0.0 s |
| VO-19 | 通过 | VoiceHoldUatTest.whatIsSaidIsContextNotLearned 0.0 s |
| VO-20 | 通过 | VoiceUatTest.aNameTypedTwiceIsListenedFor 0.0 s |
| VO-21 | 通过 | VoiceUatTest.aWordDeletedOrBlockedIsNotListenedFor 0.0 s |
| VO-22 | 通过 | VoiceUatTest.habitsOffListensForNoneOfTheirs 0.0 s |
| VO-23 | 通过 | VoiceHoldUatTest.theTailCountsFromTheLiftAndTypesOnceRecorded 0.0 s；VoiceCaptureEndTest.fromTheLiftsFrameToTheNextWholeWindow 0.0 s |
| VO-24 | 通过 | VoiceGainTest.sameAsTheMeasuredOneSampleForSample 0.0 s；VoiceGainTest.aSteadyLevelIsLiftedToTheTargetWithinTheLimits 0.0 s |
| VO-25 | 通过 | VoiceHoldUatTest.pressingAgainEndsTheTailAndCountsForNothing 0.1 s |
| VO-26 | 通过 | VoiceTapUatTest.gettingReadyShowsTillTheMicrophoneIsOn 0.0 s；VoiceHoldUatTest.gettingReadyShowsTillTheMicrophoneIsReallyOn 0.0 s；VoiceHoldUatTest.theMicrophoneComingOnAfterTheLiftChangesNothing 0.0 s；VoiceHoldUatTest.theMicrophoneComingOnAfterItWasDroppedChangesNothing 0.0 s；VoiceHoldUatTest.theCancelHintOutlastsTheMicrophoneComingOn 0.1 s；VoiceHoldUatTest.slidingBackBeforeTheMicrophoneIsOnStillShowsGettingReady 0.1 s；VoiceOnsetTest.theFirstSampleNotZeroIsTheOnsetOnce 0.0 s |
| VO-27 | 通过 | VoiceTapUatTest.aSilentMicrophoneIsSaid 0.0 s；VoiceHoldUatTest.aSilentMicrophoneIsSaidAndListeningComesWithTheFirstSound 0.1 s；VoiceOnsetTest.twoSecondsOfZeroesIsASilentMicrophoneToldOnce 0.0 s |
| VO-28 | 通过 | VoiceTapUatTest.theMaskHasNoEnterStoppedTheKeyboardsSendsIt 0.0 s |
| VO-29 | 通过 | VoiceTapUatTest.whatIsSettledIsTypedAsItIsSaid 0.0 s；VoiceTapUatTest.theCursorMovedWhileTalkingTheTailComposesWhereItWent 0.0 s；VoiceTapUatTest.whatTheAppSentIsNotTypedAgain 0.0 s；VoiceTapUatTest.whatTheAppRewroteIsNotTypedAgainTheTalkGoesOn 0.0 s；VoiceTapUatTest.afterTheAppSentItWhatIsSaidNextStartsAfresh 0.0 s；VoiceTapUatTest.afterTheAppSentMidSegmentWhatThePolishRewroteIsNotTypedAgain 0.0 s；VoiceTapUatTest.afterTheAppSentWhatTheRecognizerHeardBeforeItKnewIsNotLost 0.0 s；VoiceTapUatTest.afterTheAppSentTheLastUtterancesTextAtTheEndTypesNothing 0.0 s；VoiceTapUatTest.polishedTheFrozenPartIsTypedAsItIsSaid 0.0 s；VoiceTapUatTest.polishedThenThePolishFailingAtTheEndOnlyWhatFollowsIsTyped 0.1 s；VoiceTapUatTest.underEnglishWhatIsSaidIsTypedOnce 0.0 s；VoiceTapUatTest.theViewsMadeAnewWhileTalkingTheTailIsTypedOnce 0.0 s；VoiceHoldUatTest.afterTheAppSentWhileHoldingWhatIsSaidNextStartsAfresh 0.1 s；VoiceTalkTest.thePolishFailingAfterANumberWrittenInDigitsTypesWhatFollowsItOnce 0.0 s |
| VO-30 | 通过 | VoiceTapFieldUatTest.anotherFieldGetsNothingTheFirstGetsWhatWasSaid 0.0 s；VoiceTapFieldUatTest.theKeyboardHiddenStopsItAndTypesTheRestOnceRecognized 0.0 s；VoiceTapFieldUatTest.theKeyboardHiddenThenAnotherFieldTheFirstKeepsWhatWasHeard 0.0 s；VoiceTapFieldUatTest.theKeyboardHiddenAfterTheStopTheRestStillComesIn 0.1 s；VoiceTapFieldUatTest.theMaskThrownAwayWithTheKeysWhatWasHeardIsTyped 0.0 s；VoiceTapFieldUatTest.inputRestartedInTheSameFieldTalksOn 0.0 s；VoiceLeaveUatTest.leftWhileTheRunIsBusyWhatComposedIsTypedOnce 0.3 s |
| VO-31 | 通过 | VoiceTapUatTest.aTapAfterTheQuietStoppedItEndsTheTail 0.0 s；VoiceTapFieldUatTest.givenUpWhatWasHeardIsTypedAfterWhatWent 0.1 s；VoiceTapFieldUatTest.givenUpWithNothingTypedSaysNothingWasHeard 0.0 s；VoiceTapFieldUatTest.givenUpWithOnlyTheTailHeardItIsTypedAndSaidCutShort 0.1 s；VoiceTapFieldUatTest.aMinuteWithNothingSaidStopsIt 0.1 s；VoiceHoldUatTest.aHoldCutShortTypesWhatWasHeard 0.0 s |
| VO-34 | 通过 | PacksUatTest.withoutTheVoicePackTheMicrophoneAsksForItAndTheSpaceDoesNothing 0.1 s；PacksUatTest.aVoicePackOlderThanTheAppTakesAsksForTheNewOneAndVoiceStaysOff 0.2 s |
| VO-35 | 通过 | VoicePolishTest.appliesAsPython 0.0 s；VoiceEndTest.aSearchAnAddressOrOneLineIsALine 0.0 s；VoiceEndTest.aChatLosesItsClosingMarkAQuestionKeepsItsOwn 0.0 s；VoiceEndTest.aLineLosesEveryEndMark 0.0 s；VoiceEndTest.elsewhereTheTextEndsAsSaidUnlessDropped 0.0 s |
| VO-36 | 通过 | VoicePolishTest.aMarkKeepsTheWidthTheRecognizerWroteItIn 0.0 s；VoicePolishTest.nothingIsWrittenAfterAFullStop 0.0 s |
| VO-38 | 通过 | VoiceChoiceTest.the user's words go in as the engine picks, never unasked 0.0 s；VoiceChoiceTest.what shows while said is never waited for, asked once a place, shown if still shown 0.0 s；VoiceChoiceTest.a word put in while said stays once nothing is asked 0.0 s；VoiceChoiceTest.a talk reads each stretch after the one kept before it 0.0 s；VoicePolishTest.theUsersWordsVoicePutInAreNoNumber 0.0 s；VoiceRememberUatTest.aWordTheModelDoesNotTakeThereIsAskedAboutAlwaysAndPutInAfter 0.2 s |
| VO-39 | 通过 | VoiceTapUatTest.aTalkThatCannotBeMadeSaysSoAndTheNextTapTalks 0.0 s；VoiceTapUatTest.aFunCallThatThrowsEndsTheTalkAndTheModelsClose 0.0 s；VoiceFailureUatTest.eachFailureSaysItsOwnMessageAndWhatWasHeardIsTyped 0.5 s；DeviceVoiceModelsMicrophoneTest.aReadThrowingIsTheMicrophoneLost 0.0 s |
| VO-40 | 通过 | DeviceVoiceModelsMicrophoneTest.closedWhileTheModelsLoadTheMicrophoneIsStopped 0.0 s |
| VO-41 | 通过 | VoiceAskUatTest.aWordTypedAgainIsAskedAboutAndRememberedOnATap 0.2 s；VoiceAskFieldTest.aFieldLeftBeforeTheEngineAnswersIsNotReadNorAskedOver 0.2 s；VoiceAskFieldTest.theCodeInTheFieldIsNotReadAsItsText 3.7 s；VoiceEditsTest.a word deleted and typed again, read the same, is asked about 0.0 s；VoiceEditsTest.the sentence's mark deleted with the word, the word typed again is asked about (review S5) 0.0 s；EnginesVoiceEditsTest.a word typed again is asked about, added on 记住 and taken off on its 撤销 0.0 s；EnginesVoiceEditsTest.a word is added read as its syllables were typed (review S2) 0.0 s；EnginesVoiceEditsTest.with an unrelated word added before, a word typed again is asked about the same 0.0 s；VoiceRememberUatTest.aNameTypedAgainIsAskedAboutCommonOrNot 1.5 s |
| VO-42 | 通过 | VoiceAskUatTest.notTappedNothingIsAdded 0.1 s；VoiceEditsTest.asked once in a window, again in the next (Q6) 0.0 s |
| VO-43 | 通过 | VoiceEditsTest.what is not asked about 0.0 s；VoiceEditsTest.where the word model would not put it in, asked whether always to 0.0 s；VoiceEditsTest.the word to ask about 0.0 s；VoiceEditsTest.typed by what is no word typed, the window ends (Q5) 0.0 s；EnginesVoiceEditsTest.nothing is followed where nothing would be learned 0.0 s；VoiceRememberUatTest.aNameTypedAgainIsAskedAboutCommonOrNot 1.5 s |
| VO-44 | 通过 | VoiceEditsTest.asked again at the same place, the word it adds takes the first's place (review M4) 0.0 s；EnginesVoiceEditsTest.asked again at the place, the first word added gives way (review M4) 0.0 s；EnginesVoiceEditsTest.with an unrelated word added before, asked again at the place, the first word added gives way 0.0 s；EnginesVoiceEditsTest.a word that does not add leaves the first be (review S8) 0.0 s |
| VO-45 | 通过 | EnginesVoiceEditsTest.a word written again on the pad is asked about, read as the characters are 0.0 s；VoiceRememberUatTest.aNameTypedAgainIsAskedAboutCommonOrNot 1.5 s |
| VO-46 | 通过 | VoiceAskUatTest.aFieldThatLearnsNothingIsNotFollowed 0.0 s；EnginesVoiceEditsTest.nothing is followed where nothing would be learned 0.0 s |
| VO-47 | 通过 | VoiceAskUatTest.aWordTypedAgainIsAskedAboutAndRememberedOnATap 0.2 s；VoiceAskUatTest.whatGoesInWhileTalkingIsNotReported 0.1 s；VoiceAskUatTest.aTalkThatPutsNothingInLeavesTheLastFollowed 0.1 s；VoiceEditsTest.a gap filled and not reported, voice going on after it, the next change is asked about 0.0 s |
| VO-48 | 通过 | VoiceEditsTest.what is not asked about 0.0 s |
| VO-49 | 通过 | VoiceEditsTest.the window ends where what happened is not sure 0.0 s；VoiceEditsTest.the anchor not read as voice's text waits for a context (review R6) 0.0 s；VoiceEditsTest.edits made other ways than Backspace at the end 0.0 s；VoiceEditsTest.an emoji's Backspace is not counted 0.0 s；VoiceEditsTest.only the last characters are kept 0.0 s；VoiceEditsTest.what the host read is cut at its length 0.0 s |
| VO-51 | 通过 | VoiceAskUatTest.howToHaveAWordRememberedIsSaidOnce 0.1 s；VoiceEditsTest.one character typed again is told once how to have it remembered (Q3) 0.0 s；EnginesVoiceEditsTest.the once-only hint is not looked for once said 0.0 s |
| VO-52 | 通过 | VoiceEditsTest.asked once in a window, again in the next (Q6) 0.0 s；EnginesVoiceEditsTest.undone, what typing the word learned stays (review S3) 0.0 s |
| VO-53 | 通过 | CodeInFieldUatTest.voiceTypedOverTheCodeTakesItAwayAndTheCodeFloatsOn 0.1 s |
| VO-57 | 通过 | VoiceFocusUatTest.theSwitchDecidesWhetherPlaybackIsPaused 0.1 s；VoiceFocusUatTest.heldTheFocusTakenStopsItAsIfLifted 0.0 s；VoiceFocusUatTest.heldTheFingerAfterTheFocusTakenDropsNothing 0.0 s；VoiceFocusUatTest.heldInTheCancelZoneWhenTheFocusIsTakenCancels 0.0 s；VoiceFocusUatTest.tappedTheFocusTakenStopsItAndTheMicrophoneStartsTheNext 0.0 s；VoiceFocusUatTest.tappedAfterTheFocusTakenOneTapEndsIt 0.0 s；VoiceFocusTest.takenTransientForSpeechAndTheSameGivenBack 0.0 s；VoiceFocusTest.whenNotToAskOrGiveBack 0.0 s；VoiceFocusTest.anotherAppTakingItIsTold 0.0 s；VoiceFocusTest.aTransientLossThenALossIsToldOnce 0.0 s；VoiceFocusTest.aLossAfterGivingBackIsNotTold 0.0 s；DeviceVoiceModelsMicrophoneTest.theFocusIsHeldWhileRecordingAndGivenBackHoweverItEnds 0.0 s；DeviceVoiceModelsMicrophoneTest.switchedOffNothingIsAsked 0.0 s；DeviceVoiceModelsMicrophoneTest.anotherAppTakingTheFocusIsToldOnce 0.1 s |
| VO-59 | 通过 | VoiceEditsTest.where the word model would not put it in, asked whether always to 0.0 s；EnginesVoiceEditsTest.corrected where the word model would not put it in, asked whether always to, judged at that place 0.0 s；EnginesVoiceEditsTest.an added word corrected again where the model left it is asked about always, and taking that back keeps it added 0.0 s；EnginesVoiceEditsTest.总是换 marked on the word list while asked, 记住 still done 0.0 s；EnginesVoiceEditsTest.总是换 goes with a deleted word and comes back with its undo, on the word list and from a candidate 0.0 s；EnginesVoiceStretchesTest.a word typed again is judged on the stretch voice told, else on its clause 0.0 s；EnginesVoiceStretchesTest.past so many characters the oldest talks go, the latest kept 0.0 s；EnginesVoiceStretchesTest.what is said is kept only while learning goes on, and forgotten as it ends 0.0 s；VoiceEditsGlueTest.a corrected word is judged on the stretch voice judged 0.0 s；WordListsTest.voiceAlwaysIsKeptBesideTheAddedList 0.0 s；VoiceRememberUatTest.aWordTheModelDoesNotTakeThereIsAskedAboutAlwaysAndPutInAfter 0.2 s |
| VO-62 | 通过 | VoiceFunUatTest.itsNoticesShowAndFallingTooFarBehindStopsTheMicrophone 0.2 s |
| VO-63 | 通过 | VoiceLeaveUatTest.aFunCallRunningWhenTheTalkEndsHoldsTheModelsTillItReturns 0.1 s；VoiceFunUatTest.itIsGivenUpByItsOwnClock 0.2 s；VoiceFunUatTest.itsClockRunsFromTheLastFinalTextNotTheLift 0.4 s |
| VO-65 | 通过 | VoiceTapUatTest.theTappedCardSaysLoadingTillTheModelsAreInAndKeepsANotice 0.0 s；VoiceWaveViewTest.loadingThePulseRunsTillTheModelsAreIn 0.0 s；VoiceWaveViewTest.loadingWithoutAnimationsThePulseStandsStill 0.0 s；VoiceFunUatTest.whileTheModelsLoadTheCardSaysLoadingThenListening 0.2 s |
| VO-66 | 通过 | VoiceHomophonesTest.theWordsFunIsToldOfAreReadLikeTheDraftTonesAndBlurredSoundsAside 0.0 s；VoiceHomophonesTest.onlyTheAlwaysWordsStayHardReplacedBesideTheHotwordPrompt 0.0 s |
| VO-67 | 通过 | VoiceEditsTest.another tone of the same syllables is asked about, voice's judgement not asked 0.0 s |
| VO-68 | 通过 | VoicePolishRepeatTest.aSentenceSaidAgainAfterAStopOrAPauseIsKept 0.0 s；VoicePolishTest.aWordSaidAgainApartIsKeptAStutterStillGoes 0.0 s |
| VO-69 | 通过 | VoicePolishTest.aTalkFunLeftUnmarkedEndsWithTheTaggersStop 0.0 s |
| VO-70 | 通过 | VoicePolishTest.aSeamsTakenOutStopIsTheTaggersMarkThereAndNeverTyped 0.0 s；FunSeamTest.a block after a pause under 3 s is recognized with the end before it, typed only up to its last clause 0.0 s |
| VO-71 | 通过 | VoiceWritingPageUatTest.theSwitchIsTheSetting 0.0 s；VoiceWritingPageUatTest.aTalkWritesAsTheFileAndTheSwitchSayNow 0.0 s |
| VO-72 | 通过 | VoiceTapUatTest.whatIsSaidIsWrittenByTheRulesTheListenerHandedOver 0.0 s；VoiceWritingPageUatTest.aRuleAddedImportedExportedSavedAndAllDeleted 0.2 s；VoiceWritingPageUatTest.aTalkWritesAsTheFileAndTheSwitchSayNow 0.0 s；VoiceWritingPageUatTest.aRuleIsEditedAndDeletedInItsDialog 0.1 s；VoiceWritingPageUatTest.aLaterVersionsFileIsNotOpened 0.1 s；VoiceWritingPageUatTest.theKeyboardSaysOnceWhatDoesNotRead 0.0 s；VoiceWritingPageUatTest.aSaveTheFileTimeMissesIsReadAll 0.0 s；VoiceWritingPageUatTest.savesOneAfterAnotherGoInAsMade 0.1 s；VoiceWritingPageUatTest.aSaveThatFailedIsMadeAgainAtTheNextLeave 0.1 s；VoicePolishRepeatTest.aSentenceSaidAgainAfterAStopOrAPauseIsKept 0.0 s；VoicePolishRepeatTest.aSentenceSaidAgainAfterASegmentsEndIsKept 0.0 s；VoicePolishRepeatTest.aSentenceSaidAgainIsNotLostWhileItIsSaid 0.1 s |
| VO-77 | 通过 | VoiceQuietTest.goldenCases 0.0 s；VoiceReadTest.bothDetectorsGetItHighPassedAsOneStream 0.0 s；VoiceHighPassTest.aCarsRumbleGoesAndSpeechStays 0.0 s；FunCutterTest.a sentence in a car's rumble is cut once silero gets it high-passed, the rumble alone is not 0.0 s |
| VO-78 | 通过 | VoiceTapUatTest.aTapTypesWhatShowsWithNoTailNorLastRecognition 0.0 s；VoiceTapUatTest.aTapBeforeAnythingShowsSaysNothingWasHeard 0.0 s；VoiceTapTest.whileListeningATapTypesWhatShowsTheQuietStops 0.0 s；VoiceTalkTest.tappedToEndWhatShowsEndsWithAStop 0.0 s |
| VO-86 | 通过 | VoiceSettingsUatTest.theVoiceSettingsReachTheDetectorAndTheRun 0.2 s |
| WD-02 | 通过 | SettingsUatTest.aBlankPinyinIsFilledIn 0.1 s |
| WD-03 | 通过 | WordsPagesUatTest.aWordAddedByHandListedCountedEditedDeleted 0.1 s；WordsUatTest.aWordAddedByHandTypedAtOnceInSentencesEditedDeleted 0.4 s |
| WD-06 | 通过 | LexiconUatTest.aWordBlockedInTheSettingsIsNoCandidate 0.2 s |
| WD-07 | 通过 | LexiconUatTest.aBlockedWordRestoredIsBack 0.3 s |
| WD-08 | 通过 | LexiconUatTest.aLearnedWordDeletedIsGone 0.6 s |
| WD-08b | 通过 | LexiconUatTest.aLearnedWordDeletedRoundAfterRoundRanksAsBefore 0.8 s |
| WD-09 | 通过 | LexiconUatTest.aWordListImportedIntoTheUserDictionary 0.2 s |
| WD-09b | 通过 | LexiconUatTest.aThousandWordsImportedIntoTheUserDictionary 0.2 s |
| WD-10 | 通过 | LexiconUatTest.anExportImportedElsewhereHasTheAddedBlockedAndLearned 0.7 s |
| WD-10a | 通过 | LexiconUatTest.aBackupKeepsTheImportedBatch 0.5 s |
| WD-10b | 通过 | LexiconUatTest.anExportOfManyLearnedWordsIsLearnedWhole 0.5 s |
| WD-11 | 通过 | DictionaryUatTest.aTextDictionaryIntoTheBase 0.0 s |
| WD-13 | 通过 | DictionaryUatTest.turnedOffThenDeleted 0.0 s |
| WD-14b | 通过 | LexiconUatTest.aDictFileIntoTheUserDictionaryRanksBecomesYoursDroppedAndUndone 0.4 s |
| WD-14e | 通过 | DictionaryUatTest.aRimeDictionaryKnownAndImported 0.0 s |
| WD-14f | 通过 | DictionaryUatTest.aFileNotSurelyReadIsRefusedWithWhy 0.0 s |
| WD-14g | 通过 | DictionaryUatTest.pastAHundredThousandWordsIsNoImportForTheUser 0.2 s |
| WD-14h | 通过 | BaseDictionaryUpgradeUatTest.v031sTextDictionariesAreUpgradedAtTheStart 0.0 s |
| WD-14i | 通过 | DictionaryUatTest.aCancelledImportChangesNothing 0.0 s |
| WD-14j | 通过 | DictionaryUatTest.turnedOffOnAndDeleted 0.0 s |
| WD-14j2 | 通过 | DictionaryUatTest.anotherTurnedOffWhileABigOneCompiles 0.1 s |
| WD-14k | 通过 | DictionaryUatTest.theThirdColumnRanksAsItIsRead 0.0 s |
| WD-14l | 通过 | DictionaryUatTest.aBinaryFileRefusedPinyinFirstRunTogetherRead 0.0 s |
| WD-14m | 通过 | DictionaryUatTest.aNameInTheBaseAlreadyAsksForTheUser 0.0 s |
| WD-14n | 通过 | DictionaryUatTest.rimesPercentWeightsImported 0.0 s |
| WD-14o | 通过 | DictionaryUatTest.theUsersCapCountsWhatWasImportedBefore 0.0 s |
| WD-14p | 通过 | DictionaryUatTest.utf8TraditionalInBig5Not 0.0 s |
| WD-14q | 通过 | DictionaryUatTest.wordsWithoutPinyinApartTooManyNotForTheBase 0.0 s；DictionaryUatTest.wordsAloneGuessedAreCountedAndTheBaseTakesThem 0.0 s |
| WD-14s | 通过 | DictionaryUatTest.anUpgradeKilledAsItConvertsIsFinishedAtTheNextStart 0.0 s |
| WD-14s2 | 通过 | DictionaryUatTest.anUpgradeKilledAfterItsConversionIsStillAnUpgrade 0.0 s |
| WD-14t | 通过 | DictionaryUatTest.turnedOffAndDeletedAsTheyConvert 0.1 s |
| WD-14t2 | 通过 | DictionaryUatTest.aTextLeftAfterAnUpgradeIsDeletedNotConvertedAgain 0.0 s |
| WD-14u | 通过 | BackupUatTest.a032BackupOnAFreshInstallBringsItsDictionaryWithoutThePage 0.2 s |
| WD-14w | 通过 | DictionaryUatTest.anImportWhileAnUpgradeConverts 0.0 s |
| WD-14x | 通过 | DictionaryUatTest.aDamagedFileIsSkippedTheRestMerged 0.0 s |
| WD-14x2 | 通过 | DictionaryUatTest.aFileDamagedHalfwayGivesWhatWasReadBefore 0.0 s |
| WD-14y | 通过 | DictionaryUatTest.aTextNotConvertedForSpaceIsKeptTillThereIsRoom 0.0 s |
| WD-14z | 通过 | LexiconUatTest.aScelFileIntoTheUserDictionaryIsImportedWords 0.2 s |
| WD-14z2 | 通过 | BaseDictionaryUpgradeUatTest.aScelFileIntoTheBaseIsConvertedAndMerged 0.0 s |
| WD-14z3 | 通过 | PinyinDictManagerTest.aBinaryDictionaryPastItsCapIsRefusedAsItIsCopied 0.0 s |
| WD-16 | 通过 | LexiconUatTest.aPhraseOfTwoLines 0.2 s |
| WD-18 | 通过 | WordsPagesUatTest.aCustomPhraseAddedEditedOnItsRowAndDeleted 1.1 s；WordsUatTest.aCustomPhraseAddedNotMovedByLearningEditedDeleted 0.2 s |
| WD-19 | 通过 | EnglishPhrasesTest.wherePhrasesGo 0.0 s；LexiconUatTest.aPhraseOnEveryKeyboard 2.1 s |
| WD-21 | 通过 | WordsPagesUatTest.theUsersWordsListsCountsAndDays 0.1 s |
| WD-22 | 通过 | LexiconUatTest.aPinUndoneInOneStep 0.2 s |
| WD-25 | 通过 | EnginesLearningTest.aClearOfEverythingEmptiesTheWordListsOfTheLinesThisBuildDoesNotRead 0.0 s；WordListsTest.aClearEmptiesTheListsAndTheLinesThatDoNotRead 0.0 s；WordListsTest.aClearDeletesAListThatDidNotRead 0.0 s；LexiconUatTest.clearingTheLearnedKeepsYourWordsUnlessAll 0.7 s |
| WD-30 | 通过 | WordsPagesUatTest.searchDeleteSeveralAndTakeThemBack 0.2 s |
| WD-33 | 通过 | LexiconUatTest.aPhraseAlreadyBeforeDoesNotMoveTheNextUp 0.2 s |
| WD-35 | 通过 | WordsPagesUatTest.aCustomPhraseAddedEditedOnItsRowAndDeleted 1.1 s |
| WD-36 | 通过 | TablePhraseOnlyCodeTest.aKeyThatEndsTheCodeCommitsNoPhrase 0.0 s；TablePhraseOnlyCodeTest.aTapTakesThePhrase 0.0 s |
| WD-37 | 通过 | ListPagesReadUatTest.anImportSaysItsCountOnTheUndoBarThatTakesBackOnlyIt 0.3 s；WordsPagesUatTest.nothingIsAddedToTheCustomPhrasesBeforeTheirFileIsRead 0.1 s |
| WD-37a | 通过 | WordsPagesUatTest.anImportFillsTheCustomPhrasesToTheirLimitAndSaysTheRest 0.1 s |
| WD-38 | 通过 | DictionaryFormatTest.aFewWordsAloneInAGbkFileWithPinyinRefuseNothing 0.0 s |
| WD-39 | 通过 | CommonWordsPageUatTest.aCommonWordAddedImportedAndExported 0.8 s；CommonWordsPageUatTest.aCommonWordEditedSwipedOffAndBackAndAllDeleted 1.3 s；CommonWordsPageUatTest.whatTheKeyboardDeletedStaysDeletedThroughThePagesEdits 0.5 s；CommonWordsPageUatTest.anEditOpenAsTheFileIsReadAgainGoesToItsWordsRow 0.5 s；LexiconUatTest.aCommonWordsReplacementsFirstByItsPinyinInitialsAndFirstThree 0.4 s |
| WD-40 | 通过 | LexiconUatTest.aCommonWordOnTheNineAnd14KeysAndInShuangpin 0.8 s |
| WD-41 | 通过 | LexiconUatTest.commonWordsOfOneKeyBeforeAPinNoneForAPart 0.4 s |
| WD-42 | 通过 | CommonWordsPageUatTest.aCommonWordAddedImportedAndExported 0.8 s；CommonWordsPageUatTest.anImportConfirmedAfterTheKeyboardDeletedKeepsTheDeletion 0.2 s；CommonWordsPageUatTest.anExportKeepsTheLinesNotRead 0.1 s |
| WD-43 | 通过 | CommonWordsPageUatTest.whatTheKeyboardDeletedStaysDeletedThroughThePagesEdits 0.5 s |
| WD-44 | 通过 | CommonWordsTest.aReplacementTwoWordsGiveIsTakenOffBoth 0.0 s；CommonWordsInSessionTest.aReplacementTwoWordsGiveDeletedFromTheKeyboardIsGoneFromBoth 0.0 s |
| WD-45 | 通过 | CommonWordsTest.replacementsAreKeptOnceNineAtMostTheWordItselfToo 0.0 s；CommonWordsInSessionTest.theWordItselfAsAReplacementGoesFirst 0.0 s |
| WD-46 | 通过 | UserWordsNotSavingTest.thePageSaysLearningIsNotSavedOnlyWhileItIsNot 0.1 s；KeptWordsTest.aPagesRefusedChangeIsToldOnceEachTimeAndNoOtherIs 0.0 s；KeptWordsTest.anEditTheDiskRefusesIsNotLeftAsOneMoreWord 0.0 s；CandidateMenuUatTest.anUndoThatFailedSaysWhatToDo 0.2 s；WordsPagesUatTest.anUndoOfARemovalNotTakenBackSaysWhy 0.1 s；LearningClearedTest.aFailedClearSaysToRestartOnlyWhenTheRecordTakesNoRewrite 0.0 s；LearningClearedTest.aBackupActThatFailedSaysToRestartOnlyIfItRewritesTheRecord 0.0 s；StatusAreaNotSavingTest.thePanelSaysLearningIsNotSavedOnlyWhileItIsNot 0.4 s；StatusAreaNotSavingTest.thePanelAsksOnlyWhetherLearningSavesNotTheOverview 4.0 s；LearnLogTest.aRecordWhoseFileDidNotOpenTakesNoRewrite 0.0 s；BackupControlTest.aRecordThatStoppedTakingWritesIsNeitherRestoredToNorRevertedAndAStashWaits 0.0 s；UnwrittenLearningControlTest.whatIsUnwrittenIsCountedARecordAndAnewOnceTheStateIsTheFiles 0.0 s；UnwrittenLearningControlTest.aPinOrANoPredictIsTakenBackByItsOppositeWhateverIsUnwritten 0.0 s；UnwrittenLearningControlTest.aForgetOnARecordThatDidNotOpenIsNoLongerTakenBack 0.0 s；LearningControlTest.aClearOfASpanTheDiskRefusedTakesItFromMemoryToo 0.0 s；LearningControlTest.aClearOfARecordThatStoppedTakingWritesFailsWithNothingCleared 0.0 s；LearningControlTest.aForgetTheFileNeverTookIsTakenBackInMemoryAndOneItHoldsFailsWithItsRewrite 0.0 s；LearningControlTest.aForgetTakenBackFailsWhereTheFileDoesNotReadOrIsStillFull 0.0 s；LearningControlTest.anActTheFileRefusedIsTakenBackOnlyWhereNothingElseIsUnwritten 0.0 s；EnginesRecordFaultTest.aRecordThatStoppedTakingWritesIsNotSaving 0.0 s；EnginesRecordFaultTest.aForgetTheDiskRefusedIsTakenBackInMemory 0.0 s；EnginesRecordFaultTest.aDeleteRefusedAfterTheOneAlikeTakesItBackOnlyWhereNothingElseIsUnwritten 0.0 s；EnginesRecordFaultTest.aForgetOnDiskWhoseRewriteFailsSaysItFailed 0.0 s；EnginesRecordFaultTest.aClearOfARecordThatStoppedTakingWritesSaysItFailed 0.0 s；EnginesRecordFaultTest.aRecordWhoseWritesKeepFailingIsNotSavingUntilOneIsWritten 0.0 s；EnginesRecordFaultTest.aRecordAWriteWasRefusedIsSavingAgainOnceAClearRewroteIt 0.0 s；RecordStoreTest.aStoreWhoseWritesKeepFailingIsNotWritingUntilOneIsWritten 0.0 s；RecordStoreTest.aStoreAWriteWasRefusedIsWritingAgainOnceTheLogIsWrittenWhole 0.0 s；RecordStoreTest.aCompactionPutInPlaceAfterAWriteRefusedIsWritingOnlyIfWrittenSince 0.0 s；RecordStoreTest.aRewriteOfALogNotOpenedAgainBehindItsCompactionThrowsAndWritesNothing 0.0 s |
| WD-47 | 通过 | EngineBridgeTest$Made.whatTheEngineCouldNotReadOrWriteIsSaidInItsOwnWords 0.0 s；EngineBridgeTest$Made.aLearningRecordThatDoesNotReadIsSaidKeptAside 0.0 s；EnginesLearningTest.aClearTakesTheCopiesOfTheRecordKeptAside 0.0 s；RecordStoreTest.recordsGarbledMidLogAreDroppedAndTheRestReadOn 0.0 s；RecordStoreTest.aLogThatIsNotOneThisReadsIsKeptAsideAndSaidSo 0.0 s |
| WD-48 | 通过 | EngineBridgeTest.aKeyboardChangeNotSavedIsSavedWithTheNext 0.0 s；EngineBridgeTest.aCommonWordsChangeNotSavedIsSavedWithTheNext 0.0 s；EngineBridgeTest$Made.whatTheEngineCouldNotReadOrWriteIsSaidInItsOwnWords 0.0 s；EngineBridgeTest$Made.aPhraseOrCommonWordNotSavedIsSaidOnceInItsOwnWordsNotAsLearning 0.0 s；WordListsTest.aListThatCannotBeWrittenIsKeptInMemory 0.0 s；EnglishBlocksTest.aBlockThatCannotBeKeptIsBlockedInMemoryAndToldAsUnsaved 0.0 s |
| WD-50 | 通过 | RareCharsUatTest.turnedOnExtensionBIsGoneTheRestStaysTurnedOffItIsBack 0.2 s；RareCharsUatTest.withEveryGroupHeldNoListedChineseInputMethodOffersOne 1.4 s |
| WD-51 | 通过 | RareCharsUatTest.byDefaultOnlyExtensionBIsHeld 0.2 s |
| WD-52 | 通过 | RareCharsPageUatTest.thePageHoldsBackAndLetsThrough 0.3 s；RareCharsPageUatTest.aDragHoldsBackARunAndOneUndoTakesItBack 0.1 s；RarePageTest.aDragSetsTheRangeToTheStartsOppositeAndLeavesTheRestAsTheyWere 0.0 s；RareCharsUatTest.theOtherOutOfTableHeldThenOneLetThrough 0.3 s |
| WD-53 | 通过 | RareCharContractTest.aGateMadeDirectlyHoldsBackEvenTheCommonest 0.0 s；RareCharsUatTest.wubiAutoCommitsTheOneLeftAndAgainChoosesOnceLetThrough 0.2 s；RareCharsUatTest.aWordWithAHeldCharacterIsNotOfferedNorPredicted 0.4 s；RareCharsUatTest.withEveryGroupHeldNoListedChineseInputMethodOffersOne 1.4 s；RareCharsUatTest.withEveryGroupHeldNoOtherKeyboardNorTableOffersOne 2.4 s |
| WD-54 | 通过 | RareCharContractTest.theHandwritingPadReadsAroundWhatIsHeld 0.0 s；RareCharsUatTest.handwritingStrokesPartsAndGlideOfferNoneHeld 0.4 s；RareCharsUatTest.withEveryGroupHeldNoListedChineseInputMethodOffersOne 1.4 s；RareCharsUatTest.withEveryGroupHeldNoOtherKeyboardNorTableOffersOne 2.4 s |
| WD-55 | 通过 | UserDataManagerTest.theConfigDataAndThemesAreBackedUpWhereBackupsHaveThemAndRestoredIntoTheirOwnDirectories 0.4 s；UserDataManagerTest.theUsersTextFilesFollowTheBackupItsCollectionsAndDotEntriesStay 1.6 s；RareCharsUatTest.turnedOnExtensionBIsGoneTheRestStaysTurnedOffItIsBack 0.2 s |
| WD-56 | 通过 | RareCharsPageUatTest.aUserWordWithACharacterHeldIsMarkedAndLetThrough 0.2 s；RareChoiceTest.theCharactersHeldInAWord 0.0 s；HeldWordsTest.theUserModelAsksItsWordsAsTheDictionarysAndTheUsersByText 0.0 s |
| WD-57 | 通过 | RareCharsTouchTest.aGroupOpenedPutsTheSearchsKeyboardAway 0.1 s；RareCharsPageUatTest.aSearchFindsASpellingOrThePastedCharacter 0.1 s；RareCharsPageUatTest.resetATurnAndALaterVersionsFile 0.2 s |
| WD-58 | 通过 | VoiceAskUatTest.theSwitchOffAsksNothing 0.0 s；WordsPagesUatTest.theUsersWordsListsCountsAndDays 0.1 s |
| WD-59 | 通过 | VoiceAskUatTest.aWordTypedAgainIsAskedAboutAndRememberedOnATap 0.2 s；EnginesVoiceEditsTest.a word typed again is asked about, added on 记住 and taken off on its 撤销 0.0 s |
| WD-60 | 通过 | RareCharsPageUatTest.fourCardsAndOffOnlyToLookAt 0.1 s |
| WD-61 | 通过 | RareCharContractTest.theChoiceOutlivesAKeyboardSwitch 0.0 s |
| WD-62 | 通过 | SettingsCardsLayoutTest.smallPhonesWindow 0.3 s；RareCharsPageUatTest.fourCardsAndOffOnlyToLookAt 0.1 s |
| WD-63 | 通过 | RareCharsCardsUatTest.theTitleBarsUndoTakesBackTheLastStepTillASave 0.3 s；RareCharsPageUatTest.thePageHoldsBackAndLetsThrough 0.3 s |
| WD-64 | 通过 | GroupCardTest.unusable, only the strip fades and stops, the body still opens 0.0 s；SettingsCardsTest.an unusable strip is dimmed and inert 0.0 s；RareCharsPageUatTest.fourCardsAndOffOnlyToLookAt 0.1 s |
| WD-65 | 通过 | ListPagesReadUatTest.openingTheCustomPhrasesOffersNoUndoOfThePhrasesRead 0.3 s；ListPagesReadUatTest.openingOrImportingTheCommonWordsOffersNoUndoThatDeletesThem 4.2 s |
| WD-66 | 通过 | TableWordRowTest.aTablesWordReadsAsItsInputMethodAndCode 0.0 s；TableWordRowTest.aTablesWordShowsItsDay 0.0 s；TableWordRowTest.aTablesWordHasNoEdit 0.0 s；TableRegistryTest.theWordListDeletesATablesWordOrPinyinsAlone 0.0 s |
| WD-67 | 通过 | RareCharsTouchTest.theLettersJumpOnATapOrAnUpDownDragNotOnATouch 0.1 s |
| WD-68 | 通过 | HostCoreTraditionalHeldTest.繁体输出 + 屏蔽 臺，打 tai 上屏 台 0.0 s；RareCharsUatTest.underTraditionalAHeldFormLeavesItsSourceShownAndTyped 0.3 s |
| WD-69 | 通过 | CandidatesReadOnUatTest.importedWordsStayWhereTheBarShowedThemAndATapTakesThem 3.3 s |
| WD-70 | 通过 | WordsPagesUatTest.aDemotedWordIsCountedListedAndTakenBack 0.0 s；DemoteControlTest.clearingRecentKeepsItAndUndoesThePickThatLiftedIt 0.0 s；DemoteControlTest.clearingWhatWasLearnedKeepsItTillAllIsCleared 0.0 s；EnginesDemoteTest.aDemotionIsMadeFromTheMenuListedAndTakenOff 0.0 s |
| WD-72 | 通过 | EnginesLuan17PhraseTest.aPhraseWhoseKeyIsOnTheKeysIsOfferedWhereItsOrderSays 0.0 s；EnginesLuan17PhraseTest.aLetterNoKeySendsIsTypedByTheKeyLabelledWithItsInitial 0.0 s；EnginesLuan17PhraseTest.on26Keys双拼AKeyIsItsLetterAlone 0.0 s；EnginesLuan17PhraseTest.theBuiltInDatesAreNotOnAny双拼 0.0 s |
| WD-80 | 通过 | OpenedFilesUatTest.theTextImportsPickAnyFile 0.3 s；OpenedFilesUatTest.aPhraseFileOfAnyNameImportsAndOneThatIsNoTextIsRefused 0.3 s；WordListsTest.aFileWithANulIsNoText 0.0 s |
