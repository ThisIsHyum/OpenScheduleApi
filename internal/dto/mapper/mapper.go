package mapper

import (
	"time"

	"github.com/ThisIsHyum/OpenScheduleApi/internal/domain"
	"github.com/ThisIsHyum/OpenScheduleApi/internal/dto"
)

func NewSchedule(lessons []domain.Lesson, replaces []domain.Replace, calls []domain.Call, groupID uint, date time.Time) dto.ScheduleResponse {
	if len(lessons) == 0 && len(replaces) == 0 {
		return dto.ScheduleResponse{}
	}

	mapReplaces := make(map[uint]dto.ScheduleReplaceResponse)
	for _, replace := range replaces {
		mapReplaces[replace.Order] = dto.ScheduleReplaceResponse{
			Title:   replace.Title,
			Cabinet: replace.Cabinet,
			Teacher: replace.Teacher,
		}
	}

	mapCalls := make(map[time.Weekday]map[uint]domain.Call)

	for _, call := range calls {
		if mapCalls[call.Weekday] == nil {
			mapCalls[call.Weekday] = make(map[uint]domain.Call)
		}
		mapCalls[call.Weekday][call.Order] = call
	}
	lessonResponses := make([]dto.ScheduleLessonResponse, 0, len(lessons))
	for _, lesson := range lessons {
		var replace *dto.ScheduleReplaceResponse
		if r, ok := mapReplaces[lesson.Order]; ok {
			replace = &r
			delete(mapReplaces, lesson.Order)
		}
		lessonResponses = append(lessonResponses, newScheduleLesson(lesson, replace, mapCalls))
	}
	for order, replace := range mapReplaces {
		lessonResponses = append(lessonResponses,
			newScheduleLesson(
				domain.Lesson{Order: order, Date: date}, &replace, mapCalls),
		)
	}

	scheduleResponse := dto.ScheduleResponse{
		GroupID: groupID,
		Date:    date,
		Lessons: lessonResponses,
	}
	return scheduleResponse
}

func NewSchedules(lessons []domain.Lesson, replaces []domain.Replace, calls []domain.Call, groupID uint) []dto.ScheduleResponse {
	if len(lessons) == 0 && len(replaces) == 0 {
		return nil
	}

	mapReplaces := make(map[time.Time]map[uint]dto.ScheduleReplaceResponse)
	for _, replace := range replaces {
		if mapReplaces[replace.Date] == nil {
			mapReplaces[replace.Date] = make(map[uint]dto.ScheduleReplaceResponse)
		}
		mapReplaces[replace.Date][replace.Order] = dto.ScheduleReplaceResponse{
			Title:   replace.Title,
			Cabinet: replace.Cabinet,
			Teacher: replace.Teacher,
		}
	}

	mapCalls := make(map[time.Weekday]map[uint]domain.Call)

	for _, call := range calls {
		if mapCalls[call.Weekday] == nil {
			mapCalls[call.Weekday] = make(map[uint]domain.Call)
		}
		mapCalls[call.Weekday][call.Order] = call
	}
	lessonResponses := make(map[time.Time][]dto.ScheduleLessonResponse)
	for _, lesson := range lessons {
		var replace *dto.ScheduleReplaceResponse
		if mapReplaces, ok := mapReplaces[lesson.Date]; ok {
			if r, ok := mapReplaces[lesson.Order]; ok {
				replace = &r
				delete(mapReplaces, lesson.Order)
			}
		}
		lessonResponses[lesson.Date] =
			append(lessonResponses[lesson.Date], newScheduleLesson(lesson, replace, mapCalls))
	}
	for date, replaces := range mapReplaces {
		for order, replace := range replaces {
			lessonResponses[date] = append(lessonResponses[date],
				newScheduleLesson(
					domain.Lesson{Order: order, Date: date}, &replace, mapCalls),
			)
		}
	}
	scheduleResponses := []dto.ScheduleResponse{}
	for t, resps := range lessonResponses {
		scheduleResponses = append(scheduleResponses, dto.ScheduleResponse{
			GroupID: groupID, Date: t,
			Lessons: resps,
		})
	}
	return scheduleResponses
}

func newScheduleLesson(lesson domain.Lesson, replace *dto.ScheduleReplaceResponse, mapCalls map[time.Weekday]map[uint]domain.Call) dto.ScheduleLessonResponse {
	return dto.ScheduleLessonResponse{
		Title:     lesson.Title,
		Cabinet:   lesson.Cabinet,
		Teacher:   lesson.Teacher,
		Order:     lesson.Order,
		Replace:   replace,
		StartTime: dto.HourMinute(mapCalls[lesson.Date.Weekday()][lesson.Order].Begins),
		EndTime:   dto.HourMinute(mapCalls[lesson.Date.Weekday()][lesson.Order].Ends),
	}
}
