package filters

import (
	"errors"
	"time"

	"github.com/ThisIsHyum/OpenScheduleApi/internal/weekdays"
)

type Week string
type Day string

const (
	Today    Day = "today"
	Tomorrow Day = "tomorrow"

	Previous Week = "previous"
	Current  Week = "current"
	Next     Week = "next"
)

type ScheduleFilter struct {
	LikeTitle, LikeCabinet, LikeTeacher string

	From time.Time
	To   *time.Time
}

func NewScheduleFilter(date, week, weekday, day,
	title, teacher, cabinet string) (ScheduleFilter, error) {

	if err := validateCombinations(date, week, weekday, day); err != nil {
		return ScheduleFilter{}, err
	}

	filter := ScheduleFilter{
		LikeTitle:   title,
		LikeCabinet: cabinet,
		LikeTeacher: teacher,
	}

	if date != "" {
		dateTime, err := time.Parse(time.DateOnly, date)
		if err != nil {
			return ScheduleFilter{}, errors.New("invalid date format (expected yyyy-mm-dd)")
		}
		filter.From = dateTime
		return filter, nil
	}

	switch Day(day) {
	case Today:
		filter.From = time.Now()
		return filter, nil
	case Tomorrow:
		filter.From = time.Now().AddDate(0, 0, 1)
		return filter, nil
	case "":
	default:
		return ScheduleFilter{}, errors.New("invalid day (expected 'today' or 'tomorrow')")
	}

	if weekday == "" && week == "" {
		return ScheduleFilter{}, errors.New("no valid parameters provided")
	}

	var weekOffset int
	switch Week(week) {
	case Previous:
		weekOffset = -1
	case Current, "":
		weekOffset = 0
	case Next:
		weekOffset = 1
	default:
		return ScheduleFilter{}, errors.New("invalid week (expected previous, current, next)")
	}

	if weekday == "" {
		var to time.Time
		filter.From, to = weekdays.WeekBounds(weekOffset)
		filter.To = &to
		return filter, nil
	}

	wday, exists := weekdays.ParseWeekday(weekday)
	if !exists {
		return ScheduleFilter{}, errors.New("invalid weekday")
	}

	filter.From = weekdays.GetDateByWeekday(wday, weekOffset)
	return filter, nil
}

func validateCombinations(date, week, weekday, day string) error {
	if date != "" && (week != "" || weekday != "" || day != "") {
		return errors.New(
			"parameter 'date' cannot be combined with 'week', 'weekday' or 'day'")
	}
	if day != "" && (week != "" || weekday != "" || date != "") {
		return errors.New(
			"parameter 'day' cannot be combined with 'week', 'weekday' or 'date'")
	}
	return nil
}
